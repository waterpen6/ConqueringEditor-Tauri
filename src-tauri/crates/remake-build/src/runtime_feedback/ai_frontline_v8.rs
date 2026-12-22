use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"        // Spending the last movement on harmless fire must not hide next-turn contact losses.
        score -= rangedSafety.Risk(position, army, nullptr, nullptr, removed) * 6;
    }
"######], after: r######"        // Spending the last movement on harmless fire must not hide next-turn contact losses.
        auto screen = rangedSafety.BestScreen(position, army, removed);
        score -= rangedSafety.Risk(position, army, screen ? screen : army, nullptr, removed) * 6;
    }
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"    return score;
}
"######], after: r######"    return score;
}

int ConstrainAttackValue(CArea *source, CArmy *army, CArea *target,
                         const BattleEstimate &forecast, int value) {
    if (value <= 0) return value;
    const bool reliableKill = target->armyCount == 1 && forecast.killChance >= 0.90 && forecast.deathChance <= 0.10;
    const int beforeThreat = ExpectedEnemyPower(source->country, source->id);
    const int afterThreat = reliableKill ? EnemyPowerAfterCapture(source->country, source->id, target->id) : beforeThreat;
    const bool advances = reliableKill && army->basicAbilities->canOccupy &&
        !army->basicAbilities->UsesAirstrikeAttack() && army->basicAbilities->stackSplashFalloff <= 0 &&
        source->info.sea == target->info.sea;
    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const int power = AreaPower(source), unitPower = ArmyPower(army);
    const int lost = advances || retreats ? unitPower : static_cast<int>(unitPower *
        static_cast<long long>(std::min(army->hp, forecast.counterRisk)) / std::max(1, army->hp));
    const int gap = std::max(0, DefenseLossValue(source->country, source, power-lost) -
        DefenseLossValue(source->country, source, power));
    const int risk = beforeThreat > 0 ? static_cast<int>(gap * static_cast<long long>(afterThreat) / beforeThreat) : gap;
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
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"
std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
"######], after: r######"
std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"        CArea *target = PlanningArea(id);
        if (!target || !target->info.enable || target->armyCount <= 0 ||
            !CanCountryInitiateAttack(country, ResolveDiplomaticAreaTarget(target), IsDiplomacyAiControlled(country))) return true;
        if (!ability->UsesCombatRadius()) return false;
"######], after: r######"        CArea *target = PlanningArea(id);
        if (!target || !target->info.enable || target==position) return true;
        if (!ability->UsesCombatRadius()) return false;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"    }), targets.end());
    return targets;
"######], after: r######"    }), targets.end());
    return targets;
}

std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position) {
    auto targets=PlanningAttackRange(country,army,position);
    targets.erase(std::remove_if(targets.begin(),targets.end(),[&](int id){
        auto target=PlanningArea(id);
        return target->armyCount<=0||!CanCountryInitiateAttack(country,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(country));
    }),targets.end());
    return targets;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"
int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
"######], after: r######"
int RangedScreenIndex(CArea *area) {
    int best = -1;
    long long least = LLONG_MAX;
    bool threatened = false;
    for (int i = 0; i < area->armyCount; ++i) {
        auto guard = area->GetArmy(i);
        if (!guard || guard->hp <= 0 || IsRemote(guard) || guard->IsTransport() || guard->HasCard(COMMANDER)) continue;
        long long risk = 0;
        for (int j = 0; j < area->armyCount; ++j) {
            auto remote = area->GetArmy(j);
            if (!IsRemote(remote)) continue;
            threatened |= rangedSafety.Damage(area, remote, remote) > 0;
            risk += rangedSafety.Risk(area, remote, guard);
        }
        if (risk < least) { least = risk; best = i; }
    }
    return threatened ? best : -1;
}

int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value) {
    if (value <= 0) return value;
    const int immediate = target->country == source->country ?
        std::max(0, DefenseLossValue(source->country, target, AreaPower(target)) -
            DefenseLossValue(source->country, target, AreaPower(target) + ArmyPower(army))) :
        army->basicAbilities->canOccupy ? AreaObjectiveValue(source->country, target) : 0;
    const int uncovered = std::max(0, DefenseLossValue(source->country, source, AreaPower(source, army)) -
        DefenseLossValue(source->country, source, AreaPower(source)));
    if (AreaObjectiveValue(source->country, source) >= 500 && uncovered > immediate)
        return std::min(value, 0);
    if (rangedSafety.DepartureValue(source, army) > immediate + 120) return std::min(value, 0);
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
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"    const int need = DefenseNeed(country, target->id);
    if (target->country == country && need > 0)
        score += std::max(0, DefenseLossValue(country, target, defenders) - DefenseLossValue(country, target, defenders + ownPower));
"######], after: r######"    const int need = DefenseNeed(country, target->id);
    if (target->country == country && need > 0 && !army->HasCard(COMMANDER))
        score += std::max(0, DefenseLossValue(country, target, defenders) - DefenseLossValue(country, target, defenders + ownPower));
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.cpp", before: &[r######"        score += OperationAttackValue(attack.army, attack.target->id);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
"######], after: r######"        score += OperationAttackValue(attack.army, attack.target->id);
        score = ConstrainAttackValue(attack.source, attack.army, attack.target, forecast, score);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.h", before: &[r######"int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost);
int DepartureRisk(CArea *source, CArmy *army);
"######], after: r######"int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost);
int ConstrainMoveValue(CArea *source, CArea *target, CArmy *army, int value);
int RangedScreenIndex(CArea *area);
int DepartureRisk(CArea *source, CArmy *army);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIStrategy.h", before: &[r######"std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position);
bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target);
"######], after: r######"std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position);
std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position);
bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"        ArmyDef *ability = army->basicAbilities;
        if (ability->UsesCombatRadius() || army->IsTransport()) {
"######], after: r######"        ArmyDef *ability = army->basicAbilities;
        if(horizon==0&&!army->IsTransport())for(int target:PlanningAttackRange(owner,army,position)){
            WatchPlanningMovement(target);
            const auto old=reach.contacts.find(target);
            if(old==reach.contacts.end()||old->second.second<left||
                (old->second.second==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->second.first))))
                reach.contacts[target]={current,left};
        }
        if (ability->UsesCombatRadius() || army->IsTransport()) {
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"                    position->info.sea == g_Scene.GetAdjacentArea(current, i)->info.sea);
                if (horizon == 0 && !army->IsAirForce()) {
                    const auto old = reach.contacts.find(next);
                    if (old == reach.contacts.end() || old->second.second < left ||
                        (old->second.second == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(g_Scene.GetArea(old->second.first))))
                        reach.contacts[next] = {current, left};
                }
            }
"######], after: r######"                    position->info.sea == g_Scene.GetAdjacentArea(current, i)->info.sea);
            }
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"        if (army->country == country && target->country == country) {
            if (pledgedPower[target->id] >= defenseNeeds[target->id]) { it = armyPlans.erase(it); continue; }
"######], after: r######"        if (army->country == country && target->country == country) {
            if(army->HasCard(COMMANDER)){it=armyPlans.erase(it);continue;}
            if (pledgedPower[target->id] >= defenseNeeds[target->id]) { it = armyPlans.erase(it); continue; }
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r######"    const int available = DefenseNeed(country, area->id);
    if (area->country == country && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
"######], after: r######"    const int available = DefenseNeed(country, area->id);
    if (area->country == country && !army->HasCard(COMMANDER) && area->CanContainArmy(army) && available > 0)
        return DefensePriority(country, area->id) * std::min(ArmyPower(army), available) /
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) || (!result.defense && !unit.army->basicAbilities->canOccupy);
    }), candidates.end());
"######], after: r######"    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        return allocated.count(unit.army) || (result.defense && unit.army->HasCard(COMMANDER)) ||
            (!result.defense && !unit.army->basicAbilities->canOccupy);
    }), candidates.end());
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIOperations.cpp", before: &[r######"        CArmy *guard = target->GetArmy(i);
        if (!allocated.count(guard) && std::none_of(candidates.begin(), candidates.end(),
                [&](const Participant &candidate) { return candidate.army == guard; })) fixedPower += ArmyPower(guard);
"######], after: r######"        CArmy *guard = target->GetArmy(i);
        if (!guard->HasCard(COMMANDER) && !allocated.count(guard) && std::none_of(candidates.begin(), candidates.end(),
                [&](const Participant &candidate) { return candidate.army == guard; })) fixedPower += ArmyPower(guard);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"            const auto ability = army->basicAbilities;
            // Contact fire only; long-range, air and splash risks remain separate tactical inputs.
            if (ability->targetingMode != ARMY_TARGET_ADJACENT || army->IsAirForce() ||
                IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
"######], after: r######"            const auto ability = army->basicAbilities;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
"######], after: r######"                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int next : PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"                        best[next] = {source, position, army, left};
                    // Match the runtime path's transport stop and directed movement contract.
"######], after: r######"                        best[next] = {source, position, army, left};
                }
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"    if (!position || !remote || remote->hp <= 0 || !IsRemote(remote)) return 0;
    const bool cacheable = !front && !departing && !eliminated;
    const auto key = std::make_pair(position, remote);
    const auto cached = damageCache.find(key);
    if (cacheable && cached != damageCache.end()) return cached->second;
    std::vector<CArmy *> stack;
"######], after: r######"    if (!position || !remote || remote->hp <= 0 || !IsRemote(remote)) return 0;
    const auto key = std::make_tuple(position, remote, front, departing, eliminated);
    const auto cached = damageCache.find(key);
    if (cached != damageCache.end()) return cached->second;
    std::vector<CArmy *> stack;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"            const auto ability = enemy.army->basicAbilities;
            if (ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i)
                hp[i] -= static_cast<int>(forecast.damage * std::max(0.0f, 1.0f - (i - first) / ability->stackSplashFalloff));
"######], after: r######"            const auto ability = enemy.army->basicAbilities;
            if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i)
                hp[i] -= static_cast<int>(forecast.damage * std::max(0.0f, 1.0f - (i - first) / ability->stackSplashFalloff));
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if (!freeKill) movement -= std::max(1, ability->attackCost);
        }
"######], after: r######"                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if(position->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)movement=0;
            else if (!freeKill) movement -= std::max(1, ability->attackCost);
        }
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"    const int damage = std::min(remote->hp, std::max(0, remote->hp - hp.back()));
    if (cacheable) damageCache[key] = damage;
    return damage;
"######], after: r######"    const int damage = std::min(remote->hp, std::max(0, remote->hp - hp.back()));
    if (damageCache.size() < 8192) damageCache[key] = damage;
    return damage;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r######"
int RangedSafety::MoveValue(CArea *source, CArea *target, CArmy *army) {
    int value = 0;
    if (IsRemote(army)) value += Risk(source, army) - Risk(target, army);
    if (target->country == country && !IsRemote(army) && !army->IsTransport()) {
"######], after: r######"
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

int RangedSafety::MoveValue(CArea *source, CArea *target, CArmy *army) {
    int value = 0;
    if (IsRemote(army)) {
        auto screen=BestScreen(target,army);
        value += Risk(source, army) - Risk(target, army,screen?screen:army);
    }
    if (target->country == country && !IsRemote(army) && !army->IsTransport()) {
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r######"#include <map>
#include <vector>
"######], after: r######"#include <map>
#include <tuple>
#include <vector>
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r######"    int DepartureValue(CArea *source, CArmy *army);
private:
"######], after: r######"    int DepartureValue(CArea *source, CArmy *army);
    CArmy *BestScreen(CArea *position, CArmy *remote, CArmy *eliminated = nullptr);
private:
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.h", before: &[r######"    std::map<int, std::map<int, std::vector<Contact>>> vacatedContacts;
    std::map<std::pair<CArea *, CArmy *>, int> damageCache;
};
"######], after: r######"    std::map<int, std::map<int, std::vector<Contact>>> vacatedContacts;
    std::map<std::tuple<CArea *, CArmy *, CArmy *, CArmy *, CArmy *>, int> damageCache;
};
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp", before: &[r######"    auto add = [&](int target, int value, bool attack) {
        this->targetNode.actionToNextAreaArmyIndex = armyIndex;
"######], after: r######"    auto add = [&](int target, int value, bool attack) {
        if(!attack&&target!=areaId)value=AIStrategy::ConstrainMoveValue(source,g_Scene.GetArea(target),army,value);
        this->targetNode.actionToNextAreaArmyIndex = armyIndex;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"    std::map<CCountry*,int> coreCounts,armyCounts;
    bool allKnown=true;
"######], after: r######"    std::map<CCountry*,int> coreCounts,armyCounts;
    std::map<CArmy*,std::map<int,int>> movementCache;
    struct Reinforcement { CArea *source; CArmy *army; int cost; };
    std::map<int,std::vector<Reinforcement>> reinforcementCache;
    bool reinforcementsBuilt=false;
    const std::map<int,int> &Moves(CArea *source,int index){
        auto army=source->GetArmy(index);auto found=movementCache.find(army);
        if(found==movementCache.end()){
            auto &moves=movementCache[army];
            for(const auto &move:GetAreaReachableMoves(source->id,index))moves.emplace(move);
            return moves;
        }
        return found->second;
    }
    std::string Reinforcements(CArea *target,int after,int limit){
        if(ahead)return "{\"deferred\":true}";
        if(!reinforcementsBuilt){
            reinforcementsBuilt=true;
            for(int id:country->areaIdList){auto source=Area(id);if(!source||!source->info.enable||source->country!=country)continue;
                for(int index=0;index<source->armyCount;++index){auto army=source->GetArmy(index);
                    if(!army||army->country!=country||!army->active||army->movement<=0)continue;
                    for(const auto &move:Moves(source,index)){auto to=Area(move.first);
                        if(to&&to!=source&&to->country==country)reinforcementCache[to->id].push_back({source,army,move.second});
                    }
                }
            }
            for(auto &entry:reinforcementCache)std::stable_sort(entry.second.begin(),entry.second.end(),[&](const Reinforcement &a,const Reinforcement &b){
                if(a.army->HasCard(COMMANDER)!=b.army->HasCard(COMMANDER))return !a.army->HasCard(COMMANDER);
                if(a.cost!=b.cost)return a.cost<b.cost;
                return a.source->id<b.source->id;
            });
        }
        const auto &units=reinforcementCache[target->id];const int end=std::min(static_cast<int>(units.size()),after+1+limit);
        std::ostringstream out;out<<"{\"rows\":[";
        for(int i=after+1;i<end;++i){const auto &unit=units[i];if(i>after+1)out<<',';
            out<<'['<<J(LlmUnitId(unit.army))<<','<<unit.source->id<<','<<unit.cost<<','<<unit.army->HasCard(COMMANDER)
               <<','<<tactics.Assess(unit.source,unit.army).captureRisk<<','<<tactics.Assess(target,nullptr,unit.army).captureRisk<<']';
        }
        out<<"],\"total\":"<<units.size()<<",\"nextAfter\":"<<(end<static_cast<int>(units.size())?end-1:-1)
           <<",\"columns\":[\"unit\",\"from\",\"cost\",\"commander\",\"sourceCaptureRisk\",\"arrivalCaptureRisk\"]}";
        return out.str();
    }
    bool allKnown=true;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"            <<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(a)<<",\"defense\":"<<Defense(tactics.Assess(a));
        if(detail){
"######], after: r######"            <<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(a)<<",\"defense\":"<<Defense(tactics.Assess(a));
        if(detail||tactics.Assess(a).captureRisk)
            o<<",\"reinforcements\":"<<Reinforcements(a,detail?after:-1,detail?16:4);
        if(detail){
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"        std::ostringstream o;o<<",\"combat\":{\"damage\":"<<forecast.damage<<",\"counter\":"<<forecast.counter
            <<",\"guaranteedKill\":"<<AIStrategy::CanGuaranteeKill(army,source,defender,target)
"######], after: r######"        std::ostringstream o;o<<",\"combat\":{\"damage\":"<<forecast.damage<<",\"counter\":"<<forecast.counter
            <<",\"counterRisk\":"<<forecast.counterRisk<<",\"deathChance\":"<<forecast.deathChance<<",\"killChance\":"<<forecast.killChance
            <<",\"guaranteedKill\":"<<AIStrategy::CanGuaranteeKill(army,source,defender,target)
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"            <<",\"stackCount\":"<<target->armyCount<<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(target)
            <<",\"sourceAfterCounter\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counter)))<<'}';
        if(army->basicAbilities->canOccupy&&source->info.sea==target->info.sea)
"######], after: r######"            <<",\"stackCount\":"<<target->armyCount<<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(target)
            <<",\"sourceAfterCounter\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counter)))
            <<",\"sourceAfterCounterRisk\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counterRisk)));
        if(AIStrategy::IsRemote(army))o<<",\"afterFireSafety\":{"<<SafetyFields(source,army,true)<<'}';
        o<<'}';
        if(army->basicAbilities->canOccupy&&source->info.sea==target->info.sea)
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"    }
    std::string SafetyFields(CArea *position,CArmy *army){
        std::ostringstream out;
        const int damage=safety.Damage(position,army);
        out<<"\"contactDamage\":"<<damage;
        CArmy *screen=nullptr;int screened=damage;
        if(position->country==country)for(int i=0;i<position->armyCount;++i){auto guard=position->GetArmy(i);
            if(!guard||guard==army||guard->hp<=0||AIStrategy::IsRemote(guard)||guard->IsTransport())continue;
            const int candidate=safety.Damage(position,army,guard);
            if(candidate<screened){screened=candidate;screen=guard;}
        }
        if(screen)out<<",\"screenFront\":"<<J(LlmUnitId(screen))<<",\"screenedDamage\":"<<screened;
        return out.str();
"######], after: r######"    }
    std::string SafetyFields(CArea *position,CArmy *army,bool firing=false){
        std::ostringstream out;
        const int damage=safety.Damage(position,army,firing?army:nullptr);
        out<<"\"contactDamage\":"<<damage;
        auto screen=safety.BestScreen(position,army);
        if(screen)out<<",\"screenFront\":"<<J(LlmUnitId(screen))<<",\"screenedDamage\":"<<safety.Damage(position,army,screen);
        return out.str();
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"                if(!u||u->country!=country||!u->active)continue;
                std::map<int,int> moves;for(const auto &move:GetAreaReachableMoves(id,index))moves.emplace(move);
                std::ostringstream row;row<<"{\"from\":"<<id<<",\"state\":{\"area\":"<<id<<",\"rows\":["<<UnitRow(a,u)<<"],\"frontUnit\":"<<J(LlmUnitId(a->GetArmy(0)))<<"}"
                    <<",\"sourceAfterDeparture\":"<<Defense(tactics.Assess(a,u))<<",\"targets\":[";
"######], after: r######"                if(!u||u->country!=country||!u->active)continue;
                const auto &moves=Moves(a,index);
                std::ostringstream row;row<<"{\"from\":"<<id<<",\"state\":{\"area\":"<<id<<",\"rows\":["<<UnitRow(a,u)<<"],\"frontUnit\":"<<J(LlmUnitId(a->GetArmy(0)))<<"}"
                    <<",\"commander\":"<<u->HasCard(COMMANDER)
                    <<",\"sourceAfterDeparture\":"<<Defense(tactics.Assess(a,u))<<",\"targets\":[";
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"                    row<<'['<<to<<','<<(move?moves.at(to):-1)<<','<<attack;
                    if(attack){auto defender=target->GetArmy(0);
                        if(defender){auto forecast=AIStrategy::ForecastCombat(a,a,u,target,defender,u->hp,defender->hp);
                            row<<','<<forecast.damage<<','<<forecast.counter<<','<<AIStrategy::CanGuaranteeKill(u,a,defender,target)<<','<<J(LlmUnitId(defender));
                        }
                    }row<<']';
                }
"######], after: r######"                    row<<'['<<to<<','<<(move?moves.at(to):-1)<<','<<attack;
                    if(attack&&target->GetArmy(0)){auto defender=target->GetArmy(0);
                        const auto forecast=AIStrategy::ForecastCombat(a,a,u,target,defender,u->hp,defender->hp);
                        row<<','<<forecast.damage<<','<<forecast.counter<<','<<AIStrategy::CanGuaranteeKill(u,a,defender,target)<<','<<J(LlmUnitId(defender))
                           <<','<<forecast.counterRisk<<','<<forecast.deathChance;
                    }else row<<",null,null,null,null,null,null";
                    if(move&&AIStrategy::IsRemote(u))row<<",{"<<SafetyFields(target,u)<<'}';else row<<",null";
                    row<<']';
                }
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"        out<<"},\"listedUnits\":"<<listed<<",\"complete\":"<<complete
           <<",\"targetColumns\":[\"target\",\"moveCost\",\"attack\",\"expectedDamage\",\"expectedCounter\",\"guaranteedKill\",\"defender\"]}";
        return out.str();
"######], after: r######"        out<<"},\"listedUnits\":"<<listed<<",\"complete\":"<<complete
           <<",\"targetColumns\":[\"target\",\"moveCost\",\"attack\",\"expectedDamage\",\"expectedCounter\",\"guaranteedKill\",\"defender\",\"counterRisk\",\"deathChance\",\"moveSafety\"]}";
        return out.str();
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"            int count=0,cursor=query.target;bool more=false;
            std::map<int,int> moves;for(const auto &move:GetAreaReachableMoves(a->id,index))moves.emplace(move);
            for(int id=query.target+1;id<g_Scene.areaCount;++id){
"######], after: r######"            int count=0,cursor=query.target;bool more=false;
            const auto &moves=Moves(a,index);
            for(int id=query.target+1;id<g_Scene.areaCount;++id){
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"                for(int n=0;n<g_Scene.GetNumAdjacentAreas(id)&&candidates.size()<128;++n)candidates.insert(g_Scene.GetAdjacentAreaID(id,n));
                std::map<int,int> moves;for(const auto &move:GetAreaReachableMoves(id,i))moves.emplace(move);
                int offered=0;for(int to:candidates){auto target=Area(to);if(!target||!target->info.enable||!visible[to]||to==id)continue;
"######], after: r######"                for(int n=0;n<g_Scene.GetNumAdjacentAreas(id)&&candidates.size()<128;++n)candidates.insert(g_Scene.GetAdjacentAreaID(id,n));
                const auto &moves=Moves(a,i);
                int offered=0;for(int to:candidates){auto target=Area(to);if(!target||!target->info.enable||!visible[to]||to==id)continue;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmObservation.cpp", before: &[r######"    out<<",\"traitRules\":"<<J("sailor陆军无需运输船入水，按正常移动费用扣点；sailorWaterAttackBonus是对水中陆军的额外伤害百分比。mobileRetreat受伤存活后自动撤到相邻合法己方地块，优先敌军较少方向，无路可退则不移动。crossCountry每条连接只耗1点行动力，仍遵守单向、阻断及容量限制。");
    out<<",\"contactSafetyRules\":"<<J("contactSafety按当前叠兵顺序评估可见邻接攻击敌军恢复行动力、沿已知合法路线移动后集中连续攻击的潜在伤害，contactDamage是目标远程部队可能损失的HP，非必然战果。threats列出来源、部队、兵种、接近位置及抵达后剩余行动力。同一敌军在不同落点的风险不能相加当成多支敌军。移动到友军地块仍先在前排；screenFront是需要你另发front指令才会生效的护卫，screenedDamage为换阵后的风险。screenEffects为护卫移动到前排后[被保护uid,原风险,新风险]。零值仅指当前可见近身威胁，不保证不存在远程/空袭、未知敌军、后续增援或护卫离开后的危险。新字段缺失时根据原兵种、叠兵、地形和合法动作自行判断，不假定安全。");
    out<<",\"tacticalRules\":"<<J("以最快完成实际胜利为目标。tacticalSites覆盖本国地块并按紧急程度分页，不能用battlefield抽样代替防务检查；tactics不推进回合。defense按可见敌军下次恢复行动力后、已知路线和真实射程估计依次集火，包含远程攻击与空地占领；同一敌军可威胁多个地点但不是多支兵力。expectedLoss/expectedKilled/expectedClear是均值推演，不是最坏随机结果或必然战果；不含新购卡牌、未知敌军、突破后新增路线和己方回合末恢复，specialEffects标记撤退、邻区溅射或建筑破坏等会改变估计的机制。captureRisk为当前或假设阵列可能被清空并占领；零风险不保证安全。enterEmpty表示守军不存在时敌军可进入，不能直接当作已穿过当前守军。sourceAfterDeparture只移除所选单位；arrivalDefense假设其抵达友军地块前排；sourceAfterCounter只计本次预期反击并把攻击者置前，尚未扣除敌方受到的损失；sourceIfOccupying用于检查击杀后离开原驻地的缺口。combat给出单次平均伤害与反击，按叠兵、连续攻击和真实反馈集火，不把平均击杀当必杀。lossEliminatesOwner只在本国或全图已知且按真实败亡条件确认最后目标时为真；false不代表无价值或敌国必有其它核心。所有估计仅供你独立决策，不会自动留兵、招募或代替你行动。");
"######], after: r######"    out<<",\"traitRules\":"<<J("sailor陆军无需运输船入水，按正常移动费用扣点；sailorWaterAttackBonus是对水中陆军的额外伤害百分比。mobileRetreat受伤存活后自动撤到相邻合法己方地块，优先敌军较少方向，无路可退则不移动。crossCountry每条连接只耗1点行动力，仍遵守单向、阻断及容量限制。");
    out<<",\"contactSafetyRules\":"<<J("contactSafety、moveSafety按真实叠兵与到达前排评估可见敌军恢复行动力、移动后近战/远程/空袭集中连续攻击的伤害，contactDamage为目标远程部队预计损失HP，非必然战果。threats列出来源、部队、接近位置及剩余行动力，同一敌军在多个落点不能重复计兵。screenFront为普通护卫，需要你在最后移动/开火之后另发front才生效；screenedDamage是换阵后风险。afterFireSafety按攻击者前排计算，尚未扣除敌方本次受到的损失；screenEffects为护卫到达前排后[被保护uid,原风险,新风险]。零值不覆盖未知敌军、新购卡牌、后续增援、邻区溅射与突破新路线，护卫离开需重算。旧字段缺失时按原事实查询，不假定安全。");
    out<<",\"reinforcementRules\":"<<J("reinforcements只列本回合合法可达援军，columns明确含义；sourceCaptureRisk仅移除该兵，arrivalCaptureRisk仅将其加入目标前排，均为均值估计，不等于已下令或已安全到达。默认最多4项，tactics指定target按reinforcements.nextAfter继续分页，独立于threats游标。指挥官标记commander用于进攻调配，不是常规守军。counterRisk为不利反击估计，deathChance为阵亡概率上界；sourceAfterCounterRisk用于检验不利反击后驻地缺口。新字段均可选，完整原始信息仍可分页。");
    out<<",\"tacticalRules\":"<<J("以最快完成实际胜利为目标。tacticalSites覆盖本国地块并按紧急程度分页，不能用battlefield抽样代替防务检查；tactics不推进回合。defense按可见敌军下次恢复行动力后、已知路线和真实射程估计依次集火，包含远程攻击与空地占领；同一敌军可威胁多个地点但不是多支兵力。expectedLoss/expectedKilled/expectedClear是均值推演，不是最坏随机结果或必然战果；不含新购卡牌、未知敌军、突破后新增路线和己方回合末恢复，specialEffects标记撤退、邻区溅射或建筑破坏等会改变估计的机制。captureRisk为当前或假设阵列可能被清空并占领；零风险不保证安全。enterEmpty表示守军不存在时敌军可进入，不能直接当作已穿过当前守军。sourceAfterDeparture只移除所选单位；arrivalDefense假设其抵达友军地块前排；sourceAfterCounter只计本次预期反击并把攻击者置前，尚未扣除敌方受到的损失；sourceIfOccupying用于检查击杀后离开原驻地的缺口。combat给出单次平均伤害与反击，按叠兵、连续攻击和真实反馈集火，不把平均击杀当必杀。lossEliminatesOwner只在本国或全图已知且按真实败亡条件确认最后目标时为真；false不代表无价值或敌国必有其它核心。所有估计仅供你独立决策，不会自动留兵、招募或代替你行动。");
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmTactics.cpp", before: &[r######"LlmTactics::Defense LlmTactics::Assess(CArea *area, CArmy *departing, CArmy *front, int frontHp) {
    const bool cacheable = !departing && !front;
    const auto cached = defenses.find(area->id);
    if (cacheable && cached != defenses.end()) return cached->second;
    Defense result;
"######], after: r######"LlmTactics::Defense LlmTactics::Assess(CArea *area, CArmy *departing, CArmy *front, int frontHp) {
    const auto key = std::make_tuple(area, departing, front, frontHp);
    const auto cached = defenses.find(key);
    if (cached != defenses.end()) return cached->second;
    Defense result;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmTactics.cpp", before: &[r######"    result.captureRisk = remaining == 0 && capturingSurvivor;
    if (cacheable) defenses[area->id] = result;
    return result;
"######], after: r######"    result.captureRisk = remaining == 0 && capturingSurvivor;
    if (defenses.size() < 8192) defenses[key] = result;
    return result;
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmTactics.h", before: &[r######"#include <map>
#include <vector>
"######], after: r######"#include <map>
#include <tuple>
#include <vector>
"###### },
    SourcePatch { path: "app/src/main/cpp/code/LlmTactics.h", before: &[r######"    std::map<int, std::vector<Threat>> threats;
    std::map<int, Defense> defenses;
};
"######], after: r######"    std::map<int, std::vector<Threat>> threats;
    std::map<std::tuple<CArea *, CArmy *, CArmy *, int>, Defense> defenses;
};
"###### },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r######"            "tacticalSites不是全图战场抽样：它按紧急程度覆盖本国地块；必要时用{\"type\":\"tactics\",\"after\":上页nextAfter}继续，首次after=-1；用{\"type\":\"tactics\",\"target\":本国地块,\"after\":-1}查看该地块威胁来源，按area.nextAfter继续威胁分页。这些是只读查询，仍遵守末尾最多8项规则。结束回合前核对关键据点剩余守军、远程最后前排、尚未执行的决定性进攻和行动依赖；说明放弃机会或暴露重要据点的具体取舍，而不是机械end。旧战报缺少这些可选字段时按原信息和原查询判断，不假定风险为零。" +
            "指挥官与高级单位是机动主力，不能因为珍贵就长期留在大后方、满血待命或守低威胁地点。比较其突破、集火、救援、反击与驻防贡献；普通部队足以守住时轮换主力，只有主力能挽救关键点时果断救援。依据实际攻击加成、射程、剩余战力和恢复收益决定整补，禁止为补少量血量放弃决定性机会，也不作必败冲锋。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "火箭炮等远程火力的生存必须单独评估，不能把高攻击力当成抗近战能力。逐支检查contactSafety、敌军恢复行动力后的接近路线、反击能力和实际前排；附近有友军不等于有掩护。比较先撤到低风险且仍能开火的位置、调可及时抵达的坚实护卫并front置前、集火确定消灭贴近敌军三种方案，落实具体军令和先后依赖。原地开火不能耗尽逃生行动力后把脆弱火力留给敌人；没有完全安全落点时也应比较能显著降低损失的落点。无路可退时优先护卫、换阵、集中清除近身威胁或有效补给，不能只在文字中说保护。已受可靠保护或能确定解除全部威胁时保持输出，不见敌就机械后退。护卫先到位再释放火力，撤走前排前重新核对剩余保护；移动到友军叠兵后按screenFront明确下front，不能假定自动换阵。contactDamage只覆盖可见近身威胁，仍核对炮击、空袭及未知方向。所有保护、撤退、攻击、换阵仍必须由你明确下令，本地不会代办。" +
            "regions覆盖全图，battlefield为重点战场，legal样例不是全部合法行动。ownForces是本国各驻军位置和部队表，complete=true表示已列全本国部队，此时不要为找部队重复翻阅owned。ownUnitCount和activeUnitCount为部队总数和激活数；ownForces不完整时才通过owned/units继续分页。没有驻军的领土详情按实际决策需要查询，不逐页重复扫描已知信息。previousQueries保留同一未改变战况下的已查询结果，各项使用其自己的definitions解释兵种索引；与queryResult、queryResults合并阅读，只有缺失或标记deferred的信息才再查询。queryContextTruncated时可按需重查较早页，不假定省略的数据不存在。" +
"######], after: r######"            "tacticalSites不是全图战场抽样：它按紧急程度覆盖本国地块；必要时用{\"type\":\"tactics\",\"after\":上页nextAfter}继续，首次after=-1；用{\"type\":\"tactics\",\"target\":本国地块,\"after\":-1}查看该地块威胁来源，按area.nextAfter继续威胁分页。这些是只读查询，仍遵守末尾最多8项规则。结束回合前核对关键据点剩余守军、远程最后前排、尚未执行的决定性进攻和行动依赖；说明放弃机会或暴露重要据点的具体取舍，而不是机械end。旧战报缺少这些可选字段时按原信息和原查询判断，不假定风险为零。" +
            "指挥官以主动突破、集火和消灭敌军为任务，不分配常规驻防或炮兵护卫。先让可及时到达的普通部队接防，再释放指挥官持续进攻；临时救援后立即重算进攻路线。reinforcements给出本回合合法可达援军及调离来源、到位前排后的占领风险，优先选能补缺口且不暴露更重要来源的普通兵；有可行援军时不得退守后方而无故放弃受威胁城市。援军未到不能当已在防守。多个地点共享同一候选兵时只能分配一次。明知唯一必要守军的进攻有明显反击阵亡风险，且不能可靠消灭全部威胁时，保持阵地、调援军或先用安全炮火削弱，不为攻击次数送掉城市；同时其它方向继续进攻。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "火箭炮等远程火力逐支比较敌军恢复行动力后移动加攻击的完整范围，优先敌军打不到而自己能开火的阵地。contactSafety和moveSafety已包含可见近战、远程及空袭威胁；附近有友军不等于有保护，screenedDamage仍很高的残兵不能充当可靠护卫。先用普通坚实部队接防，火力抵达或最后一次开火之后再front护卫置前；afterFireSafety显示攻击者换到前排后的风险，不可沿用开火前安全值。用counterRisk/deathChance检查不利骰点，不能只用平均反击。没有完全安全落点时选择显著降低损失的位置；无路可退则集中消灭威胁、换阵或补给。可靠保护或能确定清除威胁时继续输出，不机械后退。全部行动包括最后换阵必须由你明确下令，本地不会代办。" +
            "regions覆盖全图，battlefield为重点战场，legal样例不是全部合法行动。ownForces是本国各驻军位置和部队表，complete=true表示已列全本国部队，此时不要为找部队重复翻阅owned。ownUnitCount和activeUnitCount为部队总数和激活数；ownForces不完整时才通过owned/units继续分页。没有驻军的领土详情按实际决策需要查询，不逐页重复扫描已知信息。previousQueries保留同一未改变战况下的已查询结果，各项使用其自己的definitions解释兵种索引；与queryResult、queryResults合并阅读，只有缺失或标记deferred的信息才再查询。queryContextTruncated时可按需重查较早页，不假定省略的数据不存在。" +
"###### },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r######"            "增援按到达回合分批安排并计入在途部队，避免多个目标重复占用同一兵力。征兵服务于明确的防守或突击缺口，优先能及时形成战力的地点和兵种，核对费用、容量与生产时间；不因地块富裕无限屯兵。有可执行的获利扩张、突破或必要机动时，不让无关采购、全军hold或end抢先结束行动。" +
            "在memory中保存滚动2至4回合的具体计划：目标地点及用途、优先级、需要与已投入的兵力、增援来源及预计到达回合、进攻集结和后备队、触发改计划的条件。每轮对照真实战报记录已完成和仍未完成的阶段，未完成目标持续执行；失守、敌军转向、外交变化、路线失效或兵力损失时及时重算，不能机械重放旧动作。用国家和目标地点保存计划，部队uid只使用本轮战报中的身份。memory会随存档恢复，旧存档没有计划时从当前局面建立。" +
            "可用最多16个{\"type\":\"objective\",\"target\":地块号}记录战略目标，包含需要守住的己方重要据点；objective不触发任何行动，本地也不会据此自动调兵。你须为实际执行选择具体部队及指令。" +
"######], after: r######"            "增援按到达回合分批安排并计入在途部队，避免多个目标重复占用同一兵力。征兵服务于明确的防守或突击缺口，优先能及时形成战力的地点和兵种，核对费用、容量与生产时间；不因地块富裕无限屯兵。有可执行的获利扩张、突破或必要机动时，不让无关采购、全军hold或end抢先结束行动。" +
            "在memory中保存滚动2至4回合的具体进攻目标、普通兵接防来源与到达期限、主力释放条件和阶段成果。旧memory/lastCommand中的长期驻防安排必须按最新敌军可达范围重算，不压过本轮进攻优先原则。失守、敌军转向、外交变化、路线失效或兵力损失时调整计划；用国家和地点保存目标，uid只用本轮身份。memory随存档恢复，缺省时从当前局面建立。reinforcements和threats独立分页，各用自己的nextAfter继续tactics目标查询；已经有可行方案时直接执行，缺少关键事实才补查。" +
            "可用最多16个{\"type\":\"objective\",\"target\":地块号}记录战略目标，包含需要守住的己方重要据点；objective不触发任何行动，本地也不会据此自动调兵。你须为实际执行选择具体部队及指令。" +
"###### },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmJournalRenderer.java", before: &[r######"            if (!speech.isEmpty()) copy.append('“').append(speech).append('”').append('\n');
            if (copy.length() == 0) copy.append(r.optString("lastAction", "军令尚未送达。"));
            int executed=r.optInt("moves")+r.optInt("attacks")+r.optInt("cards")+r.optInt("rests")+r.optInt("formations");
            if(executed>0)copy.append('\n').append("已执行 ").append(executed).append(" 项军令。").append(r.optString("lastAction"));
            row.body = new StaticLayout(copy, bodyText, widthPixels, Layout.Alignment.ALIGN_NORMAL, 1.12f, dp(3), false);
            row.height = dp(52) + (row.planning ? dp(24) : 0) + row.body.getHeight() + dp(12); total += row.height + dp(10);
        }
"######], after: r######"            if (!speech.isEmpty()) copy.append('“').append(speech).append('”').append('\n');
            row.body = new StaticLayout(copy, bodyText, widthPixels, Layout.Alignment.ALIGN_NORMAL, 1.12f, dp(3), false);
            row.height = dp(52) + (row.planning ? dp(24) : 0) + (copy.length()==0?0:row.body.getHeight()) + dp(12); total += row.height + dp(10);
        }
"###### },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmJournalRenderer.java", before: &[r######"            Paint.FontMetrics metrics = text.getFontMetrics();
            String status="正在拟定下一批军令 · "+r.optInt("waitingSeconds")+"秒";
            canvas.drawText(TextUtils.ellipsize(status,text,Math.max(dp(20),body.right-x-dp(30)),TextUtils.TruncateAt.END).toString(), x + dp(21), centerY - (metrics.ascent + metrics.descent) / 2, text);
"######], after: r######"            Paint.FontMetrics metrics = text.getFontMetrics();
            String status="正在计划部署";
            canvas.drawText(TextUtils.ellipsize(status,text,Math.max(dp(20),body.right-x-dp(30)),TextUtils.TruncateAt.END).toString(), x + dp(21), centerY - (metrics.ascent + metrics.descent) / 2, text);
"###### },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAI.cpp", before: &[r######"
        int forcedBottomCandidate = -1;
"######], after: r######"
        const int screen = AIStrategy::RangedScreenIndex(area);
        if (screen >= 0) {
            if (screen == 0) continue;
            auto assist = CActionAssist::Instance();
            assist->actionNode.cardId = INVALID_CARD;
            assist->actionNode.actionType = ActionNode::MOVE_FRONT_NODE;
            assist->actionNode.startAreaId = area->id;
            assist->actionNode.targetAreaId = area->id;
            assist->actionNode.armyIndex = screen;
            assist->actionNode.x1888 = 0;
            this->action = true;
            return;
        }

        int forcedBottomCandidate = -1;
"###### },
];
