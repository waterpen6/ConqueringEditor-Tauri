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
        IsLowHealth(army, 0.3f);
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
        IsLowHealth(army, const_cast<CArmy *>(army)->HasCard(COMMANDER) ? 0.6f : 0.3f);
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
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateCombat(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
}

bool SustainableAttack(CArmy *army,const CombatForecast &hit,int health) {
    if(hit.damage<=0||health<=0||hit.counter>=health)return false;
    if(hit.counterRisk==0)return true;
    // Expected direct losses and kill probability govern the exchange; a rare
    // maximum counter-roll must not forbid every healthy assault.
    const bool valuable=IsHighValue(army)||IsRemote(army);
    return hit.deathChance<=(valuable?0.25:0.40);
}

int AttackInitiative(CArmy *army,const CombatForecast &hit) {
    const bool ground=IsLandCombat(army);
    const int role=ground?GroundUnitRole(army->basicAbilities,army->country):0;
    const int safety=static_cast<int>(std::max(0LL,1024-hit.counterRisk*1024LL/std::max(1,army->hp)));
    const int efficiency=static_cast<int>(std::min(4095LL,hit.damage*1024LL/std::max(1,hit.counter+1)));
    return (hit.counterRisk==0?20000000:0)+role*5000000+safety*4096+efficiency;
}

bool CongestedGroundExchange(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit) {
    if(!source||!target||!IsLandCombat(army)||IsRemote(army)||
       army->hp<army->GetMaxStrength()||hit.damage<=0||
       GetAreaOccupiedUnitCount(source)<GetAreaUnitCapacity(source->id))return false;
    // Congestion may waive price efficiency, never turn an ineffective attack
    // against an intact strong stack into a deliberate sacrifice.
    if(!SustainableAttack(army,hit,army->hp)&&hit.killChance<0.90)return false;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,source->id)) {
        CArea *rear=PlanningArea(id);
        if(!rear||!rear->info.enable||rear->country!=army->country)continue;
        for(int i=0;i<rear->armyCount;++i) {
            CArmy *unit=rear->GetArmy(i);
"######],
        after: r######"                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateCombat(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
}

bool SustainableAttack(CArmy *army,const CombatForecast &hit,int health) {
    if(hit.damage<=0||health<=0||hit.counter>=health)return false;
    if(hit.counterRisk==0)return true;
    // Expected direct losses and kill probability govern the exchange; a rare
    // maximum counter-roll must not forbid every healthy assault.
    const bool valuable=IsHighValue(army)||IsRemote(army);
    return hit.deathChance<=(army->HasCard(COMMANDER)?0.05:valuable?0.25:0.40);
}

int AttackInitiative(CArmy *army,const CombatForecast &hit) {
    const bool ground=IsLandCombat(army);
    const int role=ground?GroundUnitRole(army->basicAbilities,army->country):0;
    const int safety=static_cast<int>(std::max(0LL,1024-hit.counterRisk*1024LL/std::max(1,army->hp)));
    const int efficiency=static_cast<int>(std::min(4095LL,hit.damage*1024LL/std::max(1,hit.counter+1)));
    return (hit.counterRisk==0?20000000:0)+role*5000000+safety*4096+efficiency;
}

bool CongestedGroundExchange(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit) {
    if(!source||!target||!IsLandCombat(army)||IsRemote(army)||army->HasCard(COMMANDER)||
       army->hp<army->GetMaxStrength()||hit.damage<=0||
       GetAreaOccupiedUnitCount(source)<GetAreaUnitCapacity(source->id))return false;
    // Congestion may waive price efficiency, never turn an ineffective attack
    // against an intact strong stack into a deliberate sacrifice.
    if(!SustainableAttack(army,hit,army->hp)&&hit.killChance<0.90)return false;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,source->id)) {
        CArea *rear=PlanningArea(id);
        if(!rear||!rear->info.enable||rear->country!=army->country)continue;
        for(int i=0;i<rear->armyCount;++i) {
            CArmy *unit=rear->GetArmy(i);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    }
    return false;
}

void CoordinateAttacks(std::vector<AttackCandidate> &attacks,RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-fire-order");
    std::map<int,std::vector<size_t>> targets;
    for(size_t i=0;i<attacks.size();++i) {
        auto &attack=attacks[i];
        const bool pressure=CongestedGroundExchange(attack.source,attack.army,attack.target,attack.hit);
        if(attack.value<=0||(!SustainableAttack(attack.army,attack.hit,attack.army->hp)&&!pressure)) {attack.value=0;continue;}
        targets[attack.target->id].push_back(i);
    }
    for(auto &entry:targets) {
        auto &order=entry.second;
        // All candidates have a legal shot now. Enemy next-turn responses are
        // alternatives, not simultaneous prerequisites for this turn's volley.
        std::stable_sort(order.begin(),order.end(),[&](size_t a,size_t b) {
            const auto &x=attacks[a],&y=attacks[b];
            const int first=AttackInitiative(x.army,x.hit),second=AttackInitiative(y.army,y.hit);
            if(first!=second)return first>second;
"######],
        after: r######"    }
    return false;
}

void CoordinateAttacks(std::vector<AttackCandidate> &attacks,RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-fire-order");
    std::map<int,std::vector<size_t>> targets;
    for(size_t i=0;i<attacks.size();++i) {
        auto &attack=attacks[i];
        const bool pressure=CongestedGroundExchange(attack.source,attack.army,attack.target,attack.hit);
        if(attack.value<=0||(!SustainableAttack(attack.army,attack.hit,attack.army->hp)&&!pressure)||
           !safety.CommanderAttackAllowed(attack.source,attack.army,attack.target,attack.hit)) {attack.value=0;continue;}
        targets[attack.target->id].push_back(i);
    }
    for(auto &entry:targets) {
        auto &order=entry.second;
        // All candidates have a legal shot now. Enemy next-turn responses are
        // alternatives, not simultaneous prerequisites for this turn's volley.
        std::stable_sort(order.begin(),order.end(),[&](size_t a,size_t b) {
            const auto &x=attacks[a],&y=attacks[b];
            const int first=AttackInitiative(x.army,x.hit),second=AttackInitiative(y.army,y.hit);
            if(first!=second)return first>second;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"            const bool pressure=CongestedGroundExchange(attack.source,attack.army,target,hit);
            if(selected||(hit.counter>0&&!decisive&&!pressure&&gain*5LL<loss*4LL)) {attack.value=0;continue;}
            const int exposure=safety.AttackDamage(attack.source,attack.army,target,hit,false);
            const int added=std::max(0,exposure-hit.counter-safety.Damage(attack.source,attack.army));
            const int risk=DamageValue(attack.army,added);
            if(exposure>=attack.army->hp&&!decisive&&!pressure&&gain<=loss+risk) {
                attack.value=0;continue;
            }
            attack.value=std::max(1,attack.value-std::min(attack.value/2,risk));
            if(breach)attack.value+=240;
            selected=true;
        }
    }
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
    if (position == target || !target->info.enable) return false;
    const auto ability = army->basicAbilities;
    if (ability->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(country);
"######],
        after: r######"            const bool pressure=CongestedGroundExchange(attack.source,attack.army,target,hit);
            if(selected||(hit.counter>0&&!decisive&&!pressure&&gain*5LL<loss*4LL)) {attack.value=0;continue;}
            const int exposure=safety.AttackDamage(attack.source,attack.army,target,hit,false);
            const int added=std::max(0,exposure-hit.counter-safety.Damage(attack.source,attack.army));
            const int risk=DamageValue(attack.army,added);
            if(exposure>=attack.army->hp&&!decisive&&!pressure&&gain<=loss+risk) {
                attack.value=0;continue;
            }
            attack.value=std::max(1,attack.value-std::min(attack.value/2,risk));
            if(breach)attack.value+=240;
            if(IsLandCombat(attack.army)&&!attack.army->HasCard(COMMANDER)&&
               !IsLowHealth(attack.army,0.35f)&&gain>=loss&&exposure<attack.army->hp)
                attack.value+=180+std::min(240,gain-loss);
            selected=true;
        }
    }
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
    if (position == target || !target->info.enable) return false;
    const auto ability = army->basicAbilities;
    if (ability->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(country);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"            if(target->country!=source->country||(!NeedsRecovery(army)&&danger<army->hp)||
               rangedSafety.ArrivalDamage(target,army)>=danger)return 0;
        }
    }
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!reinforcement&&!DefenseAllowsDeparture(source,{army})&&
       (!(GarrisonReserved(army)&&GarrisonTransfer(army,target->id))||
        ((IsCoreDefenseSite(source->country,source->id)||source->armyCount<=1)&&!HigherPriorityDefense(source,target))))return 0;
    const bool exposed=ExpectedEnemyPower(source->country,target->id)>0||
        (source->armyCount==1&&ForecastPower(source->country,source->id)>0);
    if(exposed||IsRemote(army)) {
        const int before=rangedSafety.Damage(source,army);
        const int after=rangedSafety.ArrivalDamage(target,army);
        const int added=std::max(0,after-before);
        const int risk=DamageValue(army,added);
        if(NeedsRecovery(army)&&after>0&&after>=before)return 0;
        // Refuse an unprofitable fatal advance, not every contested firing site.
        // Existing move/operation scores already include force balance and gain.
        if(after>=army->hp&&added>0&&value<=risk)return 0;
        value-=std::min(value/2,risk);
    }
    return value;
}
"######],
        after: r######"            if(target->country!=source->country||(!NeedsRecovery(army)&&danger<army->hp)||
               rangedSafety.ArrivalDamage(target,army)>=danger)return 0;
        }
    }
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,target->id))return 0;
    if(!reinforcement&&!DefenseAllowsDeparture(source,{army})&&
       (!(GarrisonReserved(army)&&GarrisonTransfer(army,target->id))||
        ((IsCoreDefenseSite(source->country,source->id)||source->armyCount<=1)&&!HigherPriorityDefense(source,target))))return 0;
    const bool exposed=ExpectedEnemyPower(source->country,target->id)>0||
        (source->armyCount==1&&ForecastPower(source->country,source->id)>0);
    if(exposed||IsRemote(army)||army->HasCard(COMMANDER)) {
        const int before=rangedSafety.Damage(source,army);
        const int after=rangedSafety.ArrivalDamage(target,army);
        if(!rangedSafety.CommanderMoveAllowed(source,target,army,before,after))return 0;
        const int added=std::max(0,after-before);
        const int risk=DamageValue(army,added);
        if(NeedsRecovery(army)&&after>0&&after>=before)return 0;
        // Refuse an unprofitable fatal advance, not every contested firing site.
        // Existing move/operation scores already include force balance and gain.
        if(after>=army->hp&&added>0&&value<=risk)return 0;
        value-=std::min(value/2,risk);
    }
    return value;
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"#include "easytech.h"
#include "AIRangedSafety.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include "../ArmyTraits.h"
#include <algorithm>
#include <climits>
#include <queue>

namespace AIStrategy {
void RangedSafety::TouchDamage(DamageSnapshot &entry) {
    if(newestDamage==&entry)return;
    if(entry.older)entry.older->newer=entry.newer;
    else if(oldestDamage==&entry)oldestDamage=entry.newer;
    if(entry.newer)entry.newer->older=entry.older;
"######],
        after: r######"#include "easytech.h"
#include "AIRangedSafety.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include "../ArmyTraits.h"
#include "../NativeAdjacency.h"
#include <algorithm>
#include <climits>
#include <queue>

namespace AIStrategy {
void RangedSafety::TouchDamage(DamageSnapshot &entry) {
    if(newestDamage==&entry)return;
    if(entry.older)entry.older->newer=entry.newer;
    else if(oldestDamage==&entry)oldestDamage=entry.newer;
    if(entry.newer)entry.newer->older=entry.older;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    const int damage = Damage(position, remote, front, departing, eliminated, arriving);
    if (!damage) return 0;
    const long long value = UnitStrategicValue(remote);
    return static_cast<int>(std::min(1000000LL, value * damage / std::max(1, remote->GetMaxStrength()) +
        value * damage / std::max(1, remote->hp) + (damage >= remote->hp ? value : 0)));
}

int RangedSafety::DepartureValue(CArea *source, CArmy *army) {
    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}

"######],
        after: r######"}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    const int damage = Damage(position, remote, front, departing, eliminated, arriving);
    if (!damage) return 0;
    const long long value = UnitStrategicValue(remote);
    return static_cast<int>(std::min(1000000LL, value * damage / std::max(1, remote->GetMaxStrength()) +
        value * damage / std::max(1, remote->hp) + (damage >= remote->hp ? value : 0)));
}

bool RangedSafety::CommanderSupport(CArea *source,CArea *position,CArmy *army,CArea *target) {
    std::vector<int> sites=GetIncidentAdjacentAreaIDs(&g_Scene,position->id);
    sites.push_back(position->id);sites.push_back(source->id);
    std::sort(sites.begin(),sites.end());sites.erase(std::unique(sites.begin(),sites.end()),sites.end());
    long long support=0;
    const int required=std::max(1,ArmyPower(army)/3);
    for(int id:sites) {
        CArea *area=PlanningArea(id);
        if(!area||!area->info.enable||area->country!=army->country)continue;
        for(int index=0;index<area->armyCount;++index) {
            CArmy *unit=area->GetArmy(index);
            if(!unit||unit==army||!unit->basicAbilities||unit->IsTransport()||
               unit->IsNavy()!=army->IsNavy()||unit->IsAirForce()!=army->IsAirForce()||
               unit->hp<=0||IsLowHealth(unit,0.35f))continue;
            bool participates=area==position;
            auto canFire=[&](CArea *enemy) {
                if(!unit->active||unit->movement<=0||!enemy||enemy->armyCount<=0||
                   unit->basicAbilities->adjacentSplashPercent>0||
                   IsConquestScenarioArmyMovementBlocked(unit,id)||!g_Scene.CheckAttackable(id,enemy->id,index))return false;
                CArmy *defender=enemy->GetArmy(0);
                const auto hit=ForecastCombat(area,area,unit,enemy,defender,unit->hp,defender->hp);
                return SustainableAttack(unit,hit,unit->hp);
            };
            if(!participates&&target)participates=canFire(target);
            if(!participates&&!target)for(const auto &enemy:Contacts(position->id,army)) {
                if(canFire(enemy.source)){participates=true;break;}
            }
            // Nearby units count only if already in formation or able to fire;
            // a planned escort that has not arrived cannot shield the commander.
            if(participates) support+=ArmyPower(unit);
            if(support>=required)return true;
        }
    }
    return false;
}

bool RangedSafety::CommanderMoveAllowed(CArea *source,CArea *target,CArmy *army,int before,int after) {
    if(!army->HasCard(COMMANDER)||source==target)return true;
    if(after>=army->hp)return false;
    if(target->country==army->country&&after<=before)return true;
    if(after==0)return true;
    if(NeedsRecovery(army)||after*3LL>army->hp)return false;
    const bool coreRelief=target->country==army->country&&IsCoreDefenseSite(army->country,target->id);
    return coreRelief||CommanderSupport(source,target,army,nullptr);
}

bool RangedSafety::CommanderAttackAllowed(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit) {
    if(!army->HasCard(COMMANDER))return true;
    const int health=std::max(0,army->hp-hit.counterRisk);
    if(health<=0||hit.deathChance>0.05)return false;
    CArmy *defender=target->GetArmy(0);
    const bool removed=CanGuaranteeKill(army,source,defender,target);
    CArmy *screen=BestScreen(source,army,removed?defender:nullptr);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
        std::max(1,defender->hp-hit.safeDamage)+CombatRecovery(defender));
    int damage=ForecastDamage(source,army,screen?screen:army,nullptr,removed?defender:nullptr,
        nullptr,health,defender,enemyHealth);
    const auto ability=army->basicAbilities;
    const bool advances=target->armyCount==1&&hit.killChance>0&&ability->canOccupy&&
        !ability->UsesAirstrikeAttack()&&ability->stackSplashFalloff<=0&&source->info.sea==target->info.sea;
    if(advances) {
        const int capture=ForecastDamage(target,army,army,nullptr,defender,army,health,nullptr,-1);
        // Do not average a lethal capture branch with a safe non-capture branch.
        damage=std::max(damage,capture);
    }
    const int exposure=hit.counterRisk+damage;
    if(exposure>=army->hp)return false;
    const int before=Damage(source,army);
    const bool counterattack=CoreCounterattackValue(army->country,target->id)>0;
    if(NeedsRecovery(army))return !advances&&(exposure<before||
        (hit.counterRisk==0&&exposure<=before&&CombatMovementAfterAttack(army,target,army->movement,false,true)>0));
    if(exposure*3LL>army->hp)return false;
    if(!advances&&hit.counterRisk==0&&exposure<=before)return true;
    if(counterattack)return true;
    if(CommanderSupport(source,advances?target:source,army,target))return true;
    // An isolated undefended opportunity is safe only after checking the full
    // next-turn response; killing a bait unit is not itself a safety exemption.
    return hit.killChance>=0.90&&damage==0&&hit.counterRisk*5LL<=army->hp;
}

int RangedSafety::DepartureValue(CArea *source, CArmy *army) {
    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"            CArmy *unit=position->GetArmy(i);
            total+=Risk(position,unit,front,nullptr,nullptr,incoming);
        }
        return total;
    };
    long long least=risk(incoming,LLONG_MAX);
    CArmy *best=nullptr;
    for(int i=0;i<position->armyCount&&least>0;++i) {
        CArmy *guard=position->GetArmy(i);
        if(!guard||guard==incoming||guard->hp<=0||guard->country!=country||
           guard->IsTransport()||(guard->HasCard(COMMANDER)&&IsLowHealth(guard,0.4f)))continue;
        const long long next=risk(guard,least);
        if(next<least){least=next;best=guard;}
    }
    return best;
}

int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI establishes the final formation before yielding the country turn;
    // outgoing attacks still take their own immediate counterattack normally.
"######],
        after: r######"            CArmy *unit=position->GetArmy(i);
            total+=Risk(position,unit,front,nullptr,nullptr,incoming);
        }
        return total;
    };
    long long least=risk(incoming,LLONG_MAX);
    CArmy *best=nullptr;
    for(int i=0;i<position->armyCount&&least>0;++i) {
        CArmy *guard=position->GetArmy(i);
        if(!guard||guard==incoming||guard->hp<=0||guard->country!=country||
           guard->IsTransport()||(guard->HasCard(COMMANDER)&&NeedsRecovery(guard)))continue;
        const long long next=risk(guard,least);
        if(next<least){least=next;best=guard;}
    }
    return best;
}

int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI establishes the final formation before yielding the country turn;
    // outgoing attacks still take their own immediate counterattack normally.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.h",
        before: &[r######"    int Damage(CArea *position, CArmy *remote, CArmy *front = nullptr,
                CArmy *departing = nullptr, CArmy *eliminated = nullptr, CArmy *arriving = nullptr);
    int Risk(CArea *position, CArmy *remote, CArmy *front = nullptr,
              CArmy *departing = nullptr, CArmy *eliminated = nullptr, CArmy *arriving = nullptr);
    int MoveValue(CArea *source, CArea *target, CArmy *army);
    int DepartureValue(CArea *source, CArmy *army);
    CArmy *BestScreen(CArea *position, CArmy *remote, CArmy *eliminated = nullptr);
    CArmy *FormationScreen(CArea *position, CArmy *incoming = nullptr);
    int ArrivalDamage(CArea *position, CArmy *incoming);
    int AttackDamage(CArea *source, CArmy *army, CArea *target, const CombatForecast &hit, bool coordinatedBreach = false);
private:
    CArea *SourceOf(CArmy *army);
    const std::vector<Contact> &OrderedContacts(CArea *position,CArmy *remote,CArmy *departing,
                                                std::vector<Contact> &temporary);
    void SortContacts(CArea *position,CArmy *remote,CArmy *departing,std::vector<Contact> &result);
    int ForecastDamage(CArea *position, CArmy *army, CArmy *front, CArmy *departing,
                       CArmy *eliminated, CArmy *arriving, int health, CArmy *weakened, int enemyHealth);
    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
    CArmy *ComputeBestScreen(CArea *position,CArmy *remote,CArmy *eliminated);
    CArmy *ComputeFormationScreen(CArea *position,CArmy *incoming);
    using ScreenKey=std::tuple<CArea *,CArmy *,CArmy *,bool>;
"######],
        after: r######"    int Damage(CArea *position, CArmy *remote, CArmy *front = nullptr,
                CArmy *departing = nullptr, CArmy *eliminated = nullptr, CArmy *arriving = nullptr);
    int Risk(CArea *position, CArmy *remote, CArmy *front = nullptr,
              CArmy *departing = nullptr, CArmy *eliminated = nullptr, CArmy *arriving = nullptr);
    int MoveValue(CArea *source, CArea *target, CArmy *army);
    int DepartureValue(CArea *source, CArmy *army);
    CArmy *BestScreen(CArea *position, CArmy *remote, CArmy *eliminated = nullptr);
    CArmy *FormationScreen(CArea *position, CArmy *incoming = nullptr);
    int ArrivalDamage(CArea *position, CArmy *incoming);
    int AttackDamage(CArea *source, CArmy *army, CArea *target, const CombatForecast &hit, bool coordinatedBreach = false);
    bool CommanderAttackAllowed(CArea *source, CArmy *army, CArea *target, const CombatForecast &hit);
    bool CommanderMoveAllowed(CArea *source, CArea *target, CArmy *army, int before, int after);
private:
    bool CommanderSupport(CArea *source, CArea *position, CArmy *army, CArea *target);
    CArea *SourceOf(CArmy *army);
    const std::vector<Contact> &OrderedContacts(CArea *position,CArmy *remote,CArmy *departing,
                                                std::vector<Contact> &temporary);
    void SortContacts(CArea *position,CArmy *remote,CArmy *departing,std::vector<Contact> &result);
    int ForecastDamage(CArea *position, CArmy *army, CArmy *front, CArmy *departing,
                       CArmy *eliminated, CArmy *arriving, int health, CArmy *weakened, int enemyHealth);
    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
    CArmy *ComputeBestScreen(CArea *position,CArmy *remote,CArmy *eliminated);
    CArmy *ComputeFormationScreen(CArea *position,CArmy *incoming);
    using ScreenKey=std::tuple<CArea *,CArmy *,CArmy *,bool>;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"

#include <cstring>
#include <climits>
#include <algorithm>
#include <utility>
#include <vector>
#include <map>
#include <unordered_map>
#include "easytech.h"
#include "../CardAvailability.h"
#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AICampaign.h"
#include "AIOperations.h"
#include "AICardPlanning.h"
#include "AIPlanningCache.h"
#include "AIGoals.h"
"######],
        after: r######"

#include <cstring>
#include <climits>
#include <algorithm>
#include <utility>
#include <vector>
#include <map>
#include <unordered_map>
#include <queue>
#include "easytech.h"
#include "../CardAvailability.h"
#include "../GameplayRules.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AICampaign.h"
#include "AIOperations.h"
#include "AICardPlanning.h"
#include "AIPlanningCache.h"
#include "AIGoals.h"
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"} recoveryReplacement;

bool ChooseRecoveryReplacement(CCountry *country,ActionNode &action) {
    using namespace AIStrategy;
    const auto plan=recoveryReplacement;recoveryReplacement={};
    if(plan.country!=country||plan.round!=g_GameManager.currentTurnNumMinusOne||plan.epoch!=PlanningEpoch())return false;
    CArea *source=g_Scene.GetArea(plan.source),*target=g_Scene.GetArea(plan.target);
    if(!source||!target||source->country!=country||target->country!=country)return false;
    const int index=source->GetArmyIdx(plan.army);if(index<0)return false;
    if(!plan.army->active||plan.army->movement<=0||!PlanningCanMove(plan.source,plan.target,index)||
       !DefenseAllowsDeparture(source,{plan.army}))return false;
    action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::MOVE_NODE;
    action.startAreaId=plan.source;action.targetAreaId=plan.target;action.armyIndex=index;
    WriteNativeLog("AI","recovery replacement source=%d target=%d",plan.source,plan.target);
    return true;
}

void PairRecoveryReplacement(CArea *position,CArmy *wounded) {
    using namespace AIStrategy;
    recoveryReplacement={};int best=0;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,position->id)) {
"######],
        after: r######"} recoveryReplacement;

bool ChooseRecoveryReplacement(CCountry *country,ActionNode &action) {
    using namespace AIStrategy;
    const auto plan=recoveryReplacement;recoveryReplacement={};
    if(plan.country!=country||plan.round!=g_GameManager.currentTurnNumMinusOne||plan.epoch!=PlanningEpoch())return false;
    CArea *source=g_Scene.GetArea(plan.source),*target=g_Scene.GetArea(plan.target);
    if(!source||!target||source->country!=country||target->country!=country)return false;
    const int index=source->GetArmyIdx(plan.army);if(index<0)return false;
    if(!plan.army->active||plan.army->movement<=0||!PlanningCanMove(plan.source,plan.target,index)||
       !DefenseAllowsDeparture(source,{plan.army})||ConstrainMoveValue(source,target,plan.army,1)<=0)return false;
    action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::MOVE_NODE;
    action.startAreaId=plan.source;action.targetAreaId=plan.target;action.armyIndex=index;
    WriteNativeLog("AI","recovery replacement source=%d target=%d",plan.source,plan.target);
    return true;
}

void PairRecoveryReplacement(CArea *position,CArmy *wounded) {
    using namespace AIStrategy;
    recoveryReplacement={};int best=0;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,position->id)) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"
int CombatDamageValue(CArmy *army,int damage) {
    return static_cast<int>(AIStrategy::UnitStrategicValue(army)*
        static_cast<long long>(std::min(army->hp,std::max(0,damage)))/std::max(1,army->GetMaxStrength()));
}

long long ProtectedStackRisk(CArea *area,AIStrategy::RangedSafety &safety,CArmy *front=nullptr) {
    long long risk=0;
    for(int i=0;i<area->armyCount;++i) {
        CArmy *army=area->GetArmy(i);
        if(AIStrategy::IsRemote(army)||AIStrategy::NeedsRecovery(army))risk+=safety.Risk(area,army,front);
    }
    return risk;
}

bool ChooseRecoveryAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!NeedsRecovery(army)||!army->active||army->movement<=0||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int missing=std::max(0,army->GetMaxStrength()-army->hp-CombatRecovery(army));
            auto replenishment=[&](CArea *area,int cost) {
                return cost<army->movement?std::min(missing,GetAreaRestReplenishment(area,army)):0;
            };
            const int before=safety.Damage(source,army);
            int least=before,recovery=replenishment(source,0),destination=id,bestCost=0;
            CArmy *screen=safety.BestScreen(source,army);
            if(screen&&ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            if(screen) {
                const int protectedDamage=safety.Damage(source,army,screen);
                if(protectedDamage<least)least=protectedDamage;
                else screen=nullptr;
            }
            if(DefenseAllowsDeparture(source,{army})) {
                struct Retreat { int area,cost,recovery; long long pressure; };
                std::vector<Retreat> candidates;
                for(const auto &move:PlanningReachableMoves(id,index)) {
                    CArea *target=g_Scene.GetArea(move.first);
                    if(!target||target==source||!target->info.enable||target->country!=country)continue;
                    const int restored=replenishment(target,move.second);
                    if(least==0&&restored<=recovery)continue;
                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(target->id,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({target->id,move.second,restored,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Retreat &a,const Retreat &b) {
                    if(a.pressure!=b.pressure)return a.pressure<b.pressure;
                    if(a.recovery!=b.recovery)return a.recovery>b.recovery;
                    return std::tie(a.cost,a.area)<std::tie(b.cost,b.area);
                });
                // Only wounded valuable troops enter this search; reuse legal
                // reachability and compare at most 24 actual combat forecasts.
                const size_t count=std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    const auto &candidate=candidates[i];
                    CArea *target=g_Scene.GetArea(candidate.area);
                    const int damage=safety.ArrivalDamage(target,army);
                    if(damage>least || (damage==least &&
                       (candidate.recovery<recovery || (candidate.recovery==recovery&&candidate.cost>=bestCost))))continue;
                    least=damage;recovery=candidate.recovery;bestCost=candidate.cost;destination=target->id;screen=nullptr;
                }
            }
            // Trapped troops may still fight their way out instead of waiting
            // for a lethal attack that their available recovery cannot offset.
            if(destination==id&&!screen&&(recovery<=0||least>=army->hp||least>recovery+CombatRecovery(army)))continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.targetAreaId=destination;action.x1888=0;
            action.actionType=screen?ActionNode::MOVE_FRONT_NODE:ActionNode::MOVE_NODE;
            action.armyIndex=screen?source->GetArmyIdx(screen):index;
            if(!screen&&destination!=id)PairRecoveryReplacement(source,army);
            return true;
        }
    }
    return false;
}

bool ChooseRangedSafetyAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country||ForecastPower(country,id)<=0)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||!IsRemote(army)||army->hp<=0||army->IsTransport()||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int before=safety.Damage(source,army);
            if(before<=0)continue;
            CArmy *screen=safety.FormationScreen(source);
            if(screen) {
                if(ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            }
            int least=screen?safety.Damage(source,army,screen):before;
            int destination=-1;
            // Only existing residents can screen at turn end; never assume a
            // not-yet-arrived escort.
            if(least>0&&army->active&&army->movement>0&&DefenseAllowsDeparture(source,{army})) {
                struct Escape { int area,cost; long long pressure; };
"######],
        after: r######"
int CombatDamageValue(CArmy *army,int damage) {
    return static_cast<int>(AIStrategy::UnitStrategicValue(army)*
        static_cast<long long>(std::min(army->hp,std::max(0,damage)))/std::max(1,army->GetMaxStrength()));
}

long long ProtectedStackRisk(CArea *area,AIStrategy::RangedSafety &safety,CArmy *front=nullptr) {
    long long risk=0;
    for(int i=0;i<area->armyCount;++i) {
        CArmy *army=area->GetArmy(i);
        if(AIStrategy::IsRemote(army)||army->HasCard(COMMANDER)||AIStrategy::NeedsRecovery(army))risk+=safety.Risk(area,army,front);
    }
    return risk;
}

const std::vector<int> &CommanderRecoveryDistances(CArea *source,CArmy *army,int index) {
    using namespace AIStrategy;
    struct Routes { PlanningDependency dependency; int source=-1; std::vector<int> distance; };
    static std::map<CArmy *,Routes> routes;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){routes.clear();epoch=PlanningEpoch();}
    const int count=g_Scene.GetNumAreas();
    auto found=routes.find(army);
    if(found==routes.end()) {
        const size_t capacity=std::max(1,std::min(64,262144/std::max(1,count)));
        while(routes.size()>=capacity)routes.erase(routes.begin());
        found=routes.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.source==source->id&&cached.dependency.Valid())return cached.distance;
    PlanningReadScope read(cached.dependency);WatchPlanningRules();PlanningArea(source->id);
    cached.source=source->id;cached.distance.assign(count,INT_MAX);
    using Node=std::pair<int,int>;
    std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
    PlanningMoveContext movement(source->id,index,true);
    // Reverse only real friendly routes, including directional entry costs.
    // Attack routes and straight-line proximity cannot establish a supply path.
    for(int id=0;id<count;++id) {
        CArea *area=PlanningArea(id);
        if(!area||!area->info.enable||area->country!=army->country||!AreaSupportsArmyKind(area,army)||
           (id!=source->id&&!movement.CanStopAt(id))||ExpectedEnemyPower(army->country,id)>0)continue;
        const bool city=area->GetCityLevel()>0||area->GetIndustryLevel()>0||area->info.areaType==CAPITAL||
            area->info.areaType==LARGE_CITY||area->info.areaType==NORMAL_CITY||area->info.areaType==PORT;
        if(!city||GetAreaRestReplenishment(area,army)<=0)continue;
        cached.distance[id]=0;pending.emplace(0,id);
    }
    while(!pending.empty()) {
        const auto node=pending.top();pending.pop();
        if(node.first!=cached.distance[node.second])continue;
        for(int from:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
            CArea *area=PlanningArea(from);
            if(!area||!area->info.enable||area->country!=army->country||
               IsConquestScenarioArmyMovementBlocked(army,from)||!AreaSupportsArmyKind(area,army)||
               (from!=source->id&&!movement.CanStopAt(from)))continue;
            const int cost=GetArmyTransitionMovementCost(army,from,node.second);
            if(cost<=0||node.first>INT_MAX-cost||!movement.CanMoveToAdjacent(from,node.second,cost,true))continue;
            const int distance=node.first+cost;
            if(distance>=cached.distance[from])continue;
            cached.distance[from]=distance;pending.emplace(distance,from);
        }
    }
    return cached.distance;
}

bool ChooseRecoveryAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action,bool commandersOnly=false) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||(commandersOnly&&!army->HasCard(COMMANDER))||
               !NeedsRecovery(army)||!army->active||army->movement<=0||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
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
                for(const auto &move:PlanningReachableMoves(id,index)) {
                    CArea *target=g_Scene.GetArea(move.first);
                    if(!target||target==source||!target->info.enable||target->country!=country)continue;
                    const int restored=replenishment(target,move.second);
                    const int distance=supply?(*supply)[target->id]:INT_MAX;
                    if(least==0&&restored<=recovery&&distance>=remaining)continue;
                    long long pressure=0;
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
                    CArea *target=g_Scene.GetArea(targetId);
                    if(!g_Scene.CheckAttackable(id,targetId,index)||
                       (HasCoreDefenseEmergency(country)&&CoreCounterattackValue(country,targetId)<=0)||
                       CombatMovementAfterAttack(army,target,army->movement,false,true)<=0)continue;
                    CArmy *enemy=target->GetArmy(0);
                    const auto hit=ForecastCombat(source,source,army,target,enemy,army->hp,enemy->hp);
                    if(hit.counterRisk>0||!safety.CommanderAttackAllowed(source,army,target,hit))continue;
                    const int value=CombatDamageValue(enemy,hit.damage);
                    if(value>best){best=value;shot=targetId;}
                }
                // A harmless stationary shot may use surplus movement, but the
                // final point remains available for actual turn-end recovery.
                if(shot>=0) {
                    action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::ATTACK_NODE;
                    action.startAreaId=id;action.targetAreaId=shot;action.armyIndex=index;
                    return true;
                }
            }
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.targetAreaId=destination;action.x1888=0;
            action.actionType=screen?ActionNode::MOVE_FRONT_NODE:ActionNode::MOVE_NODE;
            action.armyIndex=screen?source->GetArmyIdx(screen):index;
            if(!screen&&destination!=id)PairRecoveryReplacement(source,army);
            return true;
        }
    }
    return false;
}

bool ChooseRangedSafetyAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action,bool commandersOnly=false) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
        if(!source||!source->info.enable||source->country!=country||ForecastPower(country,id)<=0)continue;
        for(int index=0;index<source->armyCount;++index) {
            CArmy *army=source->GetArmy(index);
            if(!army||(commandersOnly?!army->HasCard(COMMANDER):!IsRemote(army))||army->hp<=0||army->IsTransport()||
               IsConquestScenarioArmyMovementBlocked(army,id))continue;
            const int before=safety.Damage(source,army);
            if(before<=0)continue;
            if(commandersOnly&&before*3LL<army->hp)continue;
            CArmy *screen=safety.FormationScreen(source);
            if(screen) {
                if(ProtectedStackRisk(source,safety,screen)>=ProtectedStackRisk(source,safety))screen=nullptr;
            }
            int least=screen?safety.Damage(source,army,screen):before;
            int destination=-1;
            // Only existing residents can screen at turn end; never assume a
            // not-yet-arrived escort.
            if(least>0&&army->active&&army->movement>0&&DefenseAllowsDeparture(source,{army})) {
                struct Escape { int area,cost; long long pressure; };
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(move.first,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({move.first,move.second,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Escape &a,const Escape &b) {
                    return std::tie(a.pressure,a.cost,a.area)<std::tie(b.pressure,b.cost,b.area);
                });
                // Reuse this turn's reach/threat caches and bound expensive combat
                // comparisons to the least exposed destinations.
                const size_t count=std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    auto target=g_Scene.GetArea(candidates[i].area);
                    const int after=safety.ArrivalDamage(target,army);
                    if(after>=least)continue;
                    least=after;destination=target->id;
                    if(least==0)break;
                }
            }
            if(least>=before)continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.x1888=0;
"######],
        after: r######"                    long long pressure=0;
                    for(const auto &enemy:safety.Contacts(move.first,army))
                        pressure+=ArmyPower(enemy.army)*static_cast<long long>(std::max(1,enemy.movement));
                    candidates.push_back({move.first,move.second,pressure});
                }
                std::stable_sort(candidates.begin(),candidates.end(),[](const Escape &a,const Escape &b) {
                    return std::tie(a.pressure,a.cost,a.area)<std::tie(b.pressure,b.cost,b.area);
                });
                // Reuse this turn's reach/threat caches and bound expensive combat
                // comparisons to the least exposed destinations.
                const size_t count=commandersOnly?candidates.size():std::min<size_t>(24,candidates.size());
                for(size_t i=0;i<count;++i) {
                    auto target=g_Scene.GetArea(candidates[i].area);
                    const int after=safety.ArrivalDamage(target,army);
                    if(after>=least)continue;
                    least=after;destination=target->id;
                    if(least==0)break;
                }
            }
            if(least>=before)continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.x1888=0;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"    }
    std::stable_sort(candidates.begin(),candidates.end(),[](const Candidate &a,const Candidate &b) {
        if(a.priority!=b.priority)return a.priority>b.priority;
        return a.value!=b.value?a.value>b.value:std::tie(a.cost,a.target)<std::tie(b.cost,b.target);
    });
    int forecasts=0;
    for(const auto &candidate:candidates) {
        if(cached.result.target>=0&&candidate.priority<cached.result.priority)break;
        int value=candidate.value;
        if(candidate.pressure>0||opensThreat) {
            if(forecasts>=8)continue;
            ++forecasts;
            CArea *target=PlanningArea(candidate.target);
            const int damage=safety.ArrivalDamage(target,army);
            const int added=std::max(0,damage-safety.Damage(source,army));
            const int risk=CombatDamageValue(army,added);
            if(damage>=army->hp&&added>0&&value<=risk)continue;
            value-=risk;
        }
        if(value>0&&(cached.result.target<0||candidate.priority>cached.result.priority||value>cached.result.value)) {
            cached.result.target=candidate.target;cached.result.cost=candidate.cost;cached.result.value=value;
            cached.result.priority=candidate.priority;
        }
    }
    return cached.result;
"######],
        after: r######"    }
    std::stable_sort(candidates.begin(),candidates.end(),[](const Candidate &a,const Candidate &b) {
        if(a.priority!=b.priority)return a.priority>b.priority;
        return a.value!=b.value?a.value>b.value:std::tie(a.cost,a.target)<std::tie(b.cost,b.target);
    });
    int forecasts=0;
    for(const auto &candidate:candidates) {
        if(cached.result.target>=0&&candidate.priority<cached.result.priority)break;
        int value=candidate.value;
        if(candidate.pressure>0||opensThreat) {
            if(forecasts>=8&&!army->HasCard(COMMANDER))continue;
            ++forecasts;
            CArea *target=PlanningArea(candidate.target);
            const int damage=safety.ArrivalDamage(target,army);
            const int before=safety.Damage(source,army);
            if(!safety.CommanderMoveAllowed(source,target,army,before,damage))continue;
            const int added=std::max(0,damage-before);
            const int risk=CombatDamageValue(army,added);
            if(damage>=army->hp&&added>0&&value<=risk)continue;
            value-=risk;
        }
        if(value>0&&(cached.result.target<0||candidate.priority>cached.result.priority||value>cached.result.value)) {
            cached.result.target=candidate.target;cached.result.cost=candidate.cost;cached.result.value=value;
            cached.result.priority=candidate.priority;
        }
    }
    return cached.result;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"                this->action=true;return &CActionAssist::Instance()->actionNode;
            }
            int source=-1, index=-1, target=-1;
            if (AIStrategy::ChooseGarrisonMove(curCountry,source,index,target)>0) {
                auto &guard=CActionAssist::Instance()->actionNode;
                guard={};guard.cardId=INVALID_CARD;guard.actionType=ActionNode::MOVE_NODE;
                guard.startAreaId=source;guard.targetAreaId=target;guard.armyIndex=index;
                this->action=true;
                return &guard;
            }
        }
        ActionNode assault{};
        if(ChooseImmediateAssault(curCountry,assault,screening)) {
            auto assist=CActionAssist::Instance();
            if(!AIStrategy::PrepareAttack(curCountry,assault,assist->actionNode)) {
                assist->actionNode=assault;
                if(assault.actionType==ActionNode::ATTACK_NODE)
                    AIStrategy::AssignArmyObjective(g_Scene.GetArea(assault.startAreaId)->GetArmy(assault.armyIndex),assault.targetAreaId,2);
            }
            this->action=true;
"######],
        after: r######"                this->action=true;return &CActionAssist::Instance()->actionNode;
            }
            int source=-1, index=-1, target=-1;
            if (AIStrategy::ChooseGarrisonMove(curCountry,source,index,target)>0) {
                auto &guard=CActionAssist::Instance()->actionNode;
                guard={};guard.cardId=INVALID_CARD;guard.actionType=ActionNode::MOVE_NODE;
                guard.startAreaId=source;guard.targetAreaId=target;guard.armyIndex=index;
                this->action=true;
                return &guard;
            }
        }
        if(ChooseRecoveryAction(curCountry,screening,CActionAssist::Instance()->actionNode,true)||ChooseRangedSafetyAction(curCountry,screening,CActionAssist::Instance()->actionNode,true)) {
            this->action=true;return &CActionAssist::Instance()->actionNode;
        }
        ActionNode assault{};
        if(ChooseImmediateAssault(curCountry,assault,screening)) {
            auto assist=CActionAssist::Instance();
            if(!AIStrategy::PrepareAttack(curCountry,assault,assist->actionNode)) {
                assist->actionNode=assault;
                if(assault.actionType==ActionNode::ATTACK_NODE)
                    AIStrategy::AssignArmyObjective(g_Scene.GetArea(assault.startAreaId)->GetArmy(assault.armyIndex),assault.targetAreaId,2);
            }
            this->action=true;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"}
int UnitBattleOpportunity(CArmy *army) {
    const auto state = ReadOperationArmy(army);
    return state ? state->opportunity : 0;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    const auto order = ReadOperationOrder(army);
    if (!order || order->step < 0) return false;
    if(order->step==PlanningArmyArea(army))return false;
    if(order->defense&&!GarrisonReserved(army))return false;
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
"######],
        after: r######"}
int UnitBattleOpportunity(CArmy *army) {
    const auto state = ReadOperationArmy(army);
    return state ? state->opportunity : 0;
}
bool OperationMove(CArmy *army, int &target, int &value) {
    const auto order = ReadOperationOrder(army);
    if (!order || order->step < 0) return false;
    if(order->step==PlanningArmyArea(army))return false;
    if(order->defense&&!GarrisonReserved(army))return false;
    target = order->step; value = order->bonus;
    if(!order->defense&&order->turns<=1&&!army->HasCard(COMMANDER))value+=240;
    return true;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"#include "easytech.h"
#include "AICardPlanning.h"
#include "AICampaign.h"
#include "AIPlanningCache.h"
#include "AICombatOdds.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIOperations.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../GameplayRules.h"
#include "../MedalRules.h"
#include "../ArmyTraits.h"
#include "../NativeAdjacency.h"
#include "../MapPerformance.h"
#include "../ConquestScenarioEvents.h"
#include "../UnitMaintenance.h"
"######],
        after: r######"#include "easytech.h"
#include "AICardPlanning.h"
#include "AICampaign.h"
#include "AIPlanningCache.h"
#include "AICombatOdds.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIRangedSafety.h"
#include "AIOperations.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../GameplayRules.h"
#include "../MedalRules.h"
#include "../ArmyTraits.h"
#include "../NativeAdjacency.h"
#include "../MapPerformance.h"
#include "../ConquestScenarioEvents.h"
#include "../UnitMaintenance.h"
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"            if (kind < bestKind || (kind == bestKind && value > bestValue)) {
                best = army; bestKind = kind; bestValue = value;
            }
        }
    }
    return best;
}

bool ChooseGarrisonRelief(CCountry *country,ActionNode &action) {
    draftRelief={};
    CardDef *chosen=nullptr;int chosenArea=-1,least=INT_MAX;
    int chosenTarget=-1;CArmy *chosenResident=nullptr;
    // This detached forecast unit never enters the board or emits lifecycle
    // events. Its unindexed defense simulation cannot enter the persistent cache.
    static CArmy *draft=new CArmy;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->info.sea||area->armyCount!=1||area->country!=country||
           DefenseDeadline(country,id)!=1||area->armyDrafting||area->armyMovingIn||area->armyMovingToFront)continue;
        CArmy *resident=area->GetArmy(0);
"######],
        after: r######"            if (kind < bestKind || (kind == bestKind && value > bestValue)) {
                best = army; bestKind = kind; bestValue = value;
            }
        }
    }
    return best;
}

bool ChooseGarrisonRelief(CCountry *country,ActionNode &action) {
    draftRelief={};
    RangedSafety reliefSafety;
    bool safetyReady=false;
    CardDef *chosen=nullptr;int chosenArea=-1,least=INT_MAX;
    int chosenTarget=-1;CArmy *chosenResident=nullptr;
    // This detached forecast unit never enters the board or emits lifecycle
    // events. Its unindexed defense simulation cannot enter the persistent cache.
    static CArmy *draft=new CArmy;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->info.sea||area->armyCount!=1||area->country!=country||
           DefenseDeadline(country,id)!=1||area->armyDrafting||area->armyMovingIn||area->armyMovingToFront)continue;
        CArmy *resident=area->GetArmy(0);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"                if(g_Scene.CheckAttackableFrom(id,next->id,target,0)){opportunity=true;break;}
            if(opportunity)break;
        }
        if(!opportunity)continue;
        int departure=-1,departureValue=0;
        if(!AreaHasUnitSpace(area))for(const auto &move:PlanningReachableMoves(id,0)) {
            CArea *next=g_Scene.GetArea(move.first);
            if(!next||next==area||next->country!=country||resident->movement<=move.second||!next->CanContainArmy(resident))continue;
            const auto path=g_Scene.GetMovePathAreaIds(id,next->id,0);
            if(path.size()<2||std::any_of(path.begin(),path.end(),[&](int cell){return g_Scene.GetArea(cell)->country!=country;}))continue;
            for(int targetId:PlanningAttackTargets(country,resident,next)) {
                if(!g_Scene.CheckAttackableFrom(id,next->id,targetId,0))continue;
                CArea *target=g_Scene.GetArea(targetId);CArmy *enemy=target->GetArmy(0);
                const auto hit=ForecastCombat(area,next,resident,target,enemy,resident->hp,enemy->hp);
                const int value=DamageWorth(enemy,hit.damage)-DamageWorth(resident,hit.counter);
                if(SustainableAttack(resident,hit,resident->hp)&&value>departureValue){departureValue=value;departure=next->id;}
            }
        }
        if(!AreaHasUnitSpace(area)&&departure<0)continue;
        for(CARD_ID cardId:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
"######],
        after: r######"                if(g_Scene.CheckAttackableFrom(id,next->id,target,0)){opportunity=true;break;}
            if(opportunity)break;
        }
        if(!opportunity)continue;
        int departure=-1,departureValue=0;
        if(!AreaHasUnitSpace(area))for(const auto &move:PlanningReachableMoves(id,0)) {
            CArea *next=g_Scene.GetArea(move.first);
            if(!next||next==area||next->country!=country||resident->movement<=move.second||!next->CanContainArmy(resident))continue;
            const auto path=g_Scene.GetMovePathAreaIds(id,next->id,0);
            if(path.size()<2||std::any_of(path.begin(),path.end(),[&](int cell){return g_Scene.GetArea(cell)->country!=country;}))continue;
            if(resident->HasCard(COMMANDER)) {
                if(!safetyReady){reliefSafety.Reset(country,{},true);safetyReady=true;}
                if(!reliefSafety.CommanderMoveAllowed(area,next,resident,reliefSafety.Damage(area,resident),
                    reliefSafety.ArrivalDamage(next,resident)))continue;
            }
            for(int targetId:PlanningAttackTargets(country,resident,next)) {
                if(!g_Scene.CheckAttackableFrom(id,next->id,targetId,0))continue;
                CArea *target=g_Scene.GetArea(targetId);CArmy *enemy=target->GetArmy(0);
                const auto hit=ForecastCombat(area,next,resident,target,enemy,resident->hp,enemy->hp);
                const int value=DamageWorth(enemy,hit.damage)-DamageWorth(resident,hit.counter);
                if(SustainableAttack(resident,hit,resident->hp)&&value>departureValue){departureValue=value;departure=next->id;}
            }
        }
        if(!AreaHasUnitSpace(area)&&departure<0)continue;
        for(CARD_ID cardId:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
"######,
    },
];
