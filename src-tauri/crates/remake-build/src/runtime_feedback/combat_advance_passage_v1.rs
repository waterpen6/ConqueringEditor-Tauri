use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"}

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
"######],
        after: r######"}

int Strength(CArea *area) {
    int result = 0;
    for (int i = 0; i < area->armyCount; ++i) result += ArmyPower(area->GetArmy(i));
    return result;
}
bool CanCapture(const Participant &unit, CArea *target) {
    ArmyDef *ability = unit.army->basicAbilities;
    CArea *position = g_Scene.GetArea(unit.position);
    return !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
           CanArmyAdvanceAfterCombat(position, target, unit.army);
}
int LossValue(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
            static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength()))) +
            (damage >= army->hp ? VictoryArmyValue(army) : 0);
}

struct ApproachSite {
    PlanningDependency dependency;
    bool expansion=false;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"                    navy || army->HasCard(CARRIER) || sailor) &&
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
"######],
        after: r######"                    navy || army->HasCard(CARRIER) || sailor) &&
                CanCountryOccupyArea(owner,target,ownerAi);
            scratch.occupancySeen[id]=generation;scratch.occupancyAllowed[id]=allowed;
            return allowed;
        };
        auto &attackRange=scratch.attackRange;attackRange.clear();
        if(!transport&&!transitOnly)FillPlanningAttackRange(owner,army,position,attackRange);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);watchProjection(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target)&&CanArmyAdvanceAfterCombat(position,target,army);
            const auto old=findContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                setContact(key,{current,left,projectedHp,occupy,false});
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && occupy &&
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"    const int health=std::max(0,army->hp-hit.counter);
    if(health==0)return army->hp;
    CArmy *defender=target->GetArmy(0);
    const bool removed=coordinatedBreach||CanGuaranteeKill(army,source,defender,target);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
        std::max(1,defender->hp-hit.damage)+CombatRecovery(defender));
    CArmy *screen=BestScreen(source,army,removed?defender:nullptr);
    int damage=ForecastDamage(source,army,screen?screen:army,nullptr,removed?defender:nullptr,
                              nullptr,health,defender,enemyHealth);
    const auto ability=army->basicAbilities;
    if(target->armyCount==1&&hit.killChance>0&&ability->canOccupy&&!ability->UsesAirstrikeAttack()&&
       ability->stackSplashFalloff<=0&&source->info.sea==target->info.sea) {
        // Evaluate the capture branch with the actual survivor, never with the
        // defeated enemy stack as a shield or the attacker's pre-combat health.
        const int capture=ForecastDamage(target,army,army,nullptr,defender,army,health,nullptr,-1);
        const double probability=std::max(0.0,std::min(1.0,hit.killChance));
        damage=static_cast<int>(damage*(1.0-probability)+capture*probability);
    }
    return static_cast<int>(std::min<long long>(army->hp,hit.counter+static_cast<long long>(damage)));
}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
"######],
        after: r######"    const int health=std::max(0,army->hp-hit.counter);
    if(health==0)return army->hp;
    CArmy *defender=target->GetArmy(0);
    const bool removed=coordinatedBreach||CanGuaranteeKill(army,source,defender,target);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
        std::max(1,defender->hp-hit.damage)+CombatRecovery(defender));
    CArmy *screen=BestScreen(source,army,removed?defender:nullptr);
    int damage=ForecastDamage(source,army,screen?screen:army,nullptr,removed?defender:nullptr,
                              nullptr,health,defender,enemyHealth);
    const auto ability=army->basicAbilities;
    if(target->armyCount==1&&hit.killChance>0&&!ability->UsesAirstrikeAttack()&&
       ability->stackSplashFalloff<=0&&CanArmyAdvanceAfterCombat(source,target,army)) {
        // Evaluate the capture branch with the actual survivor, never with the
        // defeated enemy stack as a shield or the attacker's pre-combat health.
        const int capture=ForecastDamage(target,army,army,nullptr,defender,army,health,nullptr,-1);
        const double probability=std::max(0.0,std::min(1.0,hit.killChance));
        damage=static_cast<int>(damage*(1.0-probability)+capture*probability);
    }
    return static_cast<int>(std::min<long long>(army->hp,hit.counter+static_cast<long long>(damage)));
}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"    const int health=std::max(0,army->hp-hit.counterRisk);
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
"######],
        after: r######"    const int health=std::max(0,army->hp-hit.counterRisk);
    if(health<=0||hit.deathChance>0.05)return false;
    CArmy *defender=target->GetArmy(0);
    const bool removed=CanGuaranteeKill(army,source,defender,target);
    CArmy *screen=BestScreen(source,army,removed?defender:nullptr);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
        std::max(1,defender->hp-hit.safeDamage)+CombatRecovery(defender));
    int damage=ForecastDamage(source,army,screen?screen:army,nullptr,removed?defender:nullptr,
        nullptr,health,defender,enemyHealth);
    const auto ability=army->basicAbilities;
    const bool advances=target->armyCount==1&&hit.killChance>0&&
        !ability->UsesAirstrikeAttack()&&ability->stackSplashFalloff<=0&&CanArmyAdvanceAfterCombat(source,target,army);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    const int defendingHp=std::max(1,target->calcAreaArmyHp(false));
    score += static_cast<int>(AreaObjectiveValue(source->country,target)*
        static_cast<long long>(std::min(defendingHp,forecast.damage))/defendingHp);
    if (kill && survives && ability->retainMovementOnKill && target->armyCount > 1 &&
        ability->stackSplashFalloff <= 0 &&
        !(target->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement)) {
        const int savedMovement = std::min(army->movement, std::max(0, ability->attackCost));
        if (savedMovement > 0)
            score += std::min(300, savedMovement * 60 + UnitStrategicValue(target->GetArmy(1)) / 4);
    }
    if (kill && survives && target->armyCount == 1 && ability->canOccupy &&
        !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
        position->info.sea == target->info.sea) {
        const int survivingPower = static_cast<int>(static_cast<long long>(ArmyPower(army)) *
                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, EnemyPowerAfterCapture(source->country, target->id, target->id) - survivingPower);
        score += AreaObjectiveValue(source->country, target) + CapturedThreatRelief(source->country, target->id);
        score -= static_cast<int>((AreaObjectiveValue(source->country, target) + UnitStrategicValue(army)) *
            static_cast<long long>(exposed) / std::max(1, exposed + survivingPower));
        if (position == source) {
            const int oldThreat = ExpectedEnemyPower(source->country, source->id);
            const int newThreat = EnemyPowerAfterCapture(source->country, source->id, target->id);
            const int exposure = DepartureRisk(source, army) + AssignedActionCost(army, target->id);
"######],
        after: r######"    const int defendingHp=std::max(1,target->calcAreaArmyHp(false));
    score += static_cast<int>(AreaObjectiveValue(source->country,target)*
        static_cast<long long>(std::min(defendingHp,forecast.damage))/defendingHp);
    if (kill && survives && ability->retainMovementOnKill && target->armyCount > 1 &&
        ability->stackSplashFalloff <= 0 &&
        !(target->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement)) {
        const int savedMovement = std::min(army->movement, std::max(0, ability->attackCost));
        if (savedMovement > 0)
            score += std::min(300, savedMovement * 60 + UnitStrategicValue(target->GetArmy(1)) / 4);
    }
    if (kill && survives && target->armyCount == 1 &&
        !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
        CanArmyAdvanceAfterCombat(position, target, army)) {
        const int survivingPower = static_cast<int>(static_cast<long long>(ArmyPower(army)) *
                (army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposed = std::max(0, EnemyPowerAfterCapture(source->country, target->id, target->id) - survivingPower);
        score += AreaObjectiveValue(source->country, target) + CapturedThreatRelief(source->country, target->id);
        score -= static_cast<int>((AreaObjectiveValue(source->country, target) + UnitStrategicValue(army)) *
            static_cast<long long>(exposed) / std::max(1, exposed + survivingPower));
        if (position == source) {
            const int oldThreat = ExpectedEnemyPower(source->country, source->id);
            const int newThreat = EnemyPowerAfterCapture(source->country, source->id, target->id);
            const int exposure = DepartureRisk(source, army) + AssignedActionCost(army, target->id);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"        static_cast<long long>(std::min(defendingHp,forecast.damage))/defendingHp);
    return score;
}

int ConstrainAttackValue(CArea *source, CArmy *army, CArea *target,
                         const BattleEstimate &forecast, int value) {
    if (value <= 0) return value;
    if(HasCoreDefenseEmergency(source->country)&&CoreCounterattackValue(source->country,target->id)<=0)return 0;
    const bool reliableKill = target->armyCount == 1 && forecast.killChance >= 0.90 && forecast.deathChance <= 0.10;
    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const bool mayAdvance=target->armyCount==1&&forecast.killChance>0&&army->basicAbilities->canOccupy&&
        !army->basicAbilities->UsesAirstrikeAttack()&&army->basicAbilities->stackSplashFalloff<=0&&
        source->info.sea==target->info.sea;
    const bool relievesGuard=reliableKill&&GarrisonTransfer(army,source->id)&&
        DefenseAllowsDeparture(source,{army},target->id);
    // An incoming guard must retain the movement needed to complete its order.
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,source->id))return 0;
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&!relievesGuard)return 0;
    const bool guaranteed=target->armyCount==1&&CanGuaranteeKill(army,source,target->GetArmy(0),target);
    const int risk=DefenseDamageRisk(source,army,mayAdvance||retreats?0:std::max(0,army->hp-forecast.counterRisk),
        guaranteed?target->id:-1);
    if (risk > 0) return 0;
    // CoordinateAttacks compares incremental exposure after ordering the volley.
"######],
        after: r######"        static_cast<long long>(std::min(defendingHp,forecast.damage))/defendingHp);
    return score;
}

int ConstrainAttackValue(CArea *source, CArmy *army, CArea *target,
                         const BattleEstimate &forecast, int value) {
    if (value <= 0) return value;
    if(HasCoreDefenseEmergency(source->country)&&CoreCounterattackValue(source->country,target->id)<=0)return 0;
    const bool reliableKill = target->armyCount == 1 && forecast.killChance >= 0.90 && forecast.deathChance <= 0.10;
    const bool retreats = forecast.counterRisk > 0 && CanArmyRetreatFrom(source, army);
    const bool mayAdvance=target->armyCount==1&&forecast.killChance>0&&
        !army->basicAbilities->UsesAirstrikeAttack()&&army->basicAbilities->stackSplashFalloff<=0&&
        CanArmyAdvanceAfterCombat(source,target,army);
    const bool relievesGuard=reliableKill&&GarrisonTransfer(army,source->id)&&
        DefenseAllowsDeparture(source,{army},target->id);
    // An incoming guard must retain the movement needed to complete its order.
    if(GarrisonReserved(army)&&!GarrisonTransfer(army,source->id))return 0;
    if(GarrisonReserved(army)&&(mayAdvance||retreats)&&!GarrisonTransfer(army,target->id)&&!relievesGuard)return 0;
    const bool guaranteed=target->armyCount==1&&CanGuaranteeKill(army,source,target->GetArmy(0),target);
    const int risk=DefenseDamageRisk(source,army,mayAdvance||retreats?0:std::max(0,army->hp-forecast.counterRisk),
        guaranteed?target->id:-1);
    if (risk > 0) return 0;
    // CoordinateAttacks compares incremental exposure after ordering the volley.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"        best=static_cast<int>(std::min(1000000LL,score));captureUnitValue=unitValue;
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::MOVE_NODE;
        action.startAreaId=capture.source->id;action.targetAreaId=capture.move.target;
        action.armyIndex=capture.index;action.x1888=0;
    }
    std::vector<AttackCandidate> choices;
    for(const auto &attack:attacks) {
        CArea *source=attack.source,*target=attack.target;CArmy *army=attack.army,*defender=target->GetArmy(0);
        const auto &hit=attack.hit;const auto ability=army->basicAbilities;
        const bool reliable=target->armyCount==1&&hit.killChance>=0.90&&hit.deathChance<=0.10;
        const bool mayAdvance=target->armyCount==1&&hit.killChance>0&&ability->canOccupy&&
            !ability->UsesAirstrikeAttack()&&source->info.sea==target->info.sea;
        const bool retreats=hit.counterRisk>0&&CanArmyRetreatFrom(source,army);
        const bool guaranteed=target->armyCount==1&&CanGuaranteeKill(army,source,defender,target);
        const int stayingRisk=DefenseDamageRisk(source,army,std::max(0,army->hp-hit.counterRisk),guaranteed?target->id:-1);
        const int leavingRisk=mayAdvance||retreats?DefenseDamageRisk(source,army,0,guaranteed?target->id:-1):stayingRisk;
        if(stayingRisk>0||leavingRisk>0)continue;
        const int risk=retreats?leavingRisk:stayingRisk+static_cast<int>(std::max(0,leavingRisk-stayingRisk)*hit.killChance);
        const int objective=AreaObjectiveValue(country,target);
        const int gain=CombatDamageValue(defender,hit.damage),loss=CombatDamageValue(army,hit.counter);
        // Necessary guards are a constraint; attack rewards cannot release them.
        const int capture=mayAdvance?static_cast<int>(objective*hit.killChance):0;
"######],
        after: r######"        best=static_cast<int>(std::min(1000000LL,score));captureUnitValue=unitValue;
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::MOVE_NODE;
        action.startAreaId=capture.source->id;action.targetAreaId=capture.move.target;
        action.armyIndex=capture.index;action.x1888=0;
    }
    std::vector<AttackCandidate> choices;
    for(const auto &attack:attacks) {
        CArea *source=attack.source,*target=attack.target;CArmy *army=attack.army,*defender=target->GetArmy(0);
        const auto &hit=attack.hit;const auto ability=army->basicAbilities;
        const bool reliable=target->armyCount==1&&hit.killChance>=0.90&&hit.deathChance<=0.10;
        const bool mayAdvance=target->armyCount==1&&hit.killChance>0&&
            !ability->UsesAirstrikeAttack()&&CanArmyAdvanceAfterCombat(source,target,army);
        const bool retreats=hit.counterRisk>0&&CanArmyRetreatFrom(source,army);
        const bool guaranteed=target->armyCount==1&&CanGuaranteeKill(army,source,defender,target);
        const int stayingRisk=DefenseDamageRisk(source,army,std::max(0,army->hp-hit.counterRisk),guaranteed?target->id:-1);
        const int leavingRisk=mayAdvance||retreats?DefenseDamageRisk(source,army,0,guaranteed?target->id:-1):stayingRisk;
        if(stayingRisk>0||leavingRisk>0)continue;
        const int risk=retreats?leavingRisk:stayingRisk+static_cast<int>(std::max(0,leavingRisk-stayingRisk)*hit.killChance);
        const int objective=AreaObjectiveValue(country,target);
        const int gain=CombatDamageValue(defender,hit.damage),loss=CombatDamageValue(army,hit.counter);
        // Necessary guards are a constraint; attack rewards cannot release them.
        const int capture=mayAdvance?static_cast<int>(objective*hit.killChance):0;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AreaMovementCost.h",
        before: &[r######"#include <vector>
#include <utility>

int GetAreaEntryMovementCost(int areaId);
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId);
struct CArmy;
int GetArmyTransitionMovementCost(const CArmy *army, int fromAreaId, int toAreaId);
int GetAreaPathMovementCost(const std::vector<int>& path);
int GetAreaPathMovementCost(const std::vector<int>& path, const CArmy *army);
struct CArea;
int GetAreaUnitCapacity(int areaId);
int GetAreaAttackBonus(const CArea *area);
int GetAreaDefenseBonus(const CArea *area);
bool HasAreaDefenseBonus(const CArea *area);

int GetAreaOccupiedUnitCount(const CArea *area);
bool AreaHasUnitSpace(const CArea *area, int incomingCount = 1);
std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex);
std::vector<std::pair<int, int>> GetAreaReachableMoves(int startAreaId, int armyIndex);
"######],
        after: r######"#include <vector>
#include <utility>

int GetAreaEntryMovementCost(int areaId);
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId);
struct CArmy;
int GetArmyTransitionMovementCost(const CArmy *army, int fromAreaId, int toAreaId);
int GetAreaPathMovementCost(const std::vector<int>& path);
int GetAreaPathMovementCost(const std::vector<int>& path, const CArmy *army);
struct CArea;
bool CanArmyAdvanceAfterCombat(const CArea *source, const CArea *target, CArmy *army);
int GetAreaUnitCapacity(int areaId);
int GetAreaAttackBonus(const CArea *area);
int GetAreaDefenseBonus(const CArea *area);
bool HasAreaDefenseBonus(const CArea *area);

int GetAreaOccupiedUnitCount(const CArea *area);
bool AreaHasUnitSpace(const CArea *area, int incomingCount = 1);
std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex);
std::vector<std::pair<int, int>> GetAreaReachableMoves(int startAreaId, int armyIndex);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"    return true;
}

void CArea::OccupyArea(CArea *targetArea) {
    if (targetArea == nullptr || this->country == nullptr || this->armyCount <= 0 ||
        !this->info.enable || !targetArea->info.enable) {
        return;
    }

    CArmy *theArmy = this->army[0];
    if (theArmy == nullptr || !targetArea->CanContainArmy(theArmy)) {
        return;
    }
    CCountry *attacker = theArmy->country != nullptr ? theArmy->country : this->country;
    CCountry *targetCountry = targetArea->country;
    if (targetCountry != nullptr && targetCountry != attacker) {
        const bool aiControlled = IsDiplomacyAiControlled(attacker);
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled) ||
            !RegisterDiplomaticAreaOccupation(attacker, targetArea, "territory occupation")) {
            WriteNativeLog("Diplomacy", "occupation rejected start=%d target=%d",
                           this->id, targetArea->id);
"######],
        after: r######"    return true;
}

void CArea::OccupyArea(CArea *targetArea) {
    if (targetArea == nullptr || this->country == nullptr || this->armyCount <= 0 ||
        !this->info.enable || !targetArea->info.enable) {
        return;
    }

    CArmy *theArmy = this->army[0];
    if (!CanArmyAdvanceAfterCombat(this, targetArea, theArmy) || !targetArea->CanContainArmy(theArmy)) {
        return;
    }
    CCountry *attacker = theArmy->country != nullptr ? theArmy->country : this->country;
    CCountry *targetCountry = targetArea->country;
    if (targetCountry != nullptr && targetCountry != attacker) {
        const bool aiControlled = IsDiplomacyAiControlled(attacker);
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled) ||
            !RegisterDiplomaticAreaOccupation(attacker, targetArea, "territory occupation")) {
            WriteNativeLog("Diplomacy", "occupation rejected start=%d target=%d",
                           this->id, targetArea->id);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightAssist.cpp",
        before: &[r######"#include "easytech.h"
#include "../ArmyTraits.h"
#include "../AreaMovementCost.h"
#include "../NativeLog.h"
#include "../DiplomacySystem.h"
#include <queue>
#include <vector>

int CArmy::GetNumDices(int curHp) {
    int hereMaxHp = this->GetMaxStrength();
    if (hereMaxHp <= 0) {
        return 1;
    }
    int currentHp = curHp * 100;
    int x = currentHp / hereMaxHp;
    if (x <= 5) {
        return 1;
"######],
        after: r######"#include "easytech.h"
#include "../ArmyTraits.h"
#include "../AreaMovementCost.h"
#include "../NativeLog.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include <queue>
#include <vector>

bool CanArmyAdvanceAfterCombat(const CArea *source, const CArea *target, CArmy *army) {
    // Attack range does not grant movement across closed or one-way passages.
    // The attack already paid its action cost; advancing keeps that contract.
    return source && target && army && army->basicAbilities && army->basicAbilities->canOccupy &&
        source->info.enable && target->info.enable && source->info.sea == target->info.sea &&
        g_Scene.CheckAdjacent(source->id, target->id) &&
        !IsConquestScenarioArmyMovementBlocked(army, source->id) &&
        !IsConquestScenarioArmyMovementBlocked(army, target->id);
}

int CArmy::GetNumDices(int curHp) {
    int hereMaxHp = this->GetMaxStrength();
    if (hereMaxHp <= 0) {
        return 1;
    }
    int currentHp = curHp * 100;
    int x = currentHp / hereMaxHp;
    if (x <= 5) {
        return 1;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r######"#include "easytech.h"
#include "../NativeLog.h"
#include "../ArmyTraits.h"
#include "../DiplomacySystem.h"
#include "../FogOfWar.h"
#include "../../simulation/SimulationRuntime.h"
#include "../MapObjectAnchors.h"
#include "../ArmyStackPresentation.h"
#include <algorithm>
#include "../MapObjectTuning.h"

"######],
        after: r######"#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../NativeLog.h"
#include "../ArmyTraits.h"
#include "../DiplomacySystem.h"
#include "../FogOfWar.h"
#include "../../simulation/SimulationRuntime.h"
#include "../MapObjectAnchors.h"
#include "../ArmyStackPresentation.h"
#include <algorithm>
#include "../MapObjectTuning.h"

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r######"                }
            }
            if (!this->secondAttackIndex && !SimulationIsActive()) {
                WriteNativeLog("Fight", "attack movement country=%s type=%s cost=%d before=%d after=%d",
                               startArmy->country != nullptr ? startArmy->country->id : "",
                               GetArmyDefTypeName(startAbility), startAbility->attackCost,
                               movementBeforeAttack, startArmy->movement);
            }
            if (targetAreaClear){

                if (startAbility->canOccupy && startArea->info.sea == targetArea->info.sea){

                    startArea->OccupyArea(targetArea);
                }
                if ( GetRand() % 100 <= 29 ){

                    startArmy->Breakthrough();
                }
                // A kill can raise morale after occupation has already refreshed
                // encirclement, including while the attacker is still moving in.
                startArea->Encirclement();
"######],
        after: r######"                }
            }
            if (!this->secondAttackIndex && !SimulationIsActive()) {
                WriteNativeLog("Fight", "attack movement country=%s type=%s cost=%d before=%d after=%d",
                               startArmy->country != nullptr ? startArmy->country->id : "",
                               GetArmyDefTypeName(startAbility), startAbility->attackCost,
                               movementBeforeAttack, startArmy->movement);
            }
            if (targetAreaClear){

                if (CanArmyAdvanceAfterCombat(startArea, targetArea, startArmy)) {

                    startArea->OccupyArea(targetArea);
                }
                if ( GetRand() % 100 <= 29 ){

                    startArmy->Breakthrough();
                }
                // A kill can raise morale after occupation has already refreshed
                // encirclement, including while the attacker is still moving in.
                startArea->Encirclement();
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"        const auto forecast=AIStrategy::ForecastCombat(source,source,army,target,defender,army->hp,defender->hp);
        std::ostringstream o;o<<",\"combat\":{\"damage\":"<<forecast.damage<<",\"counter\":"<<forecast.counter
            <<",\"counterRisk\":"<<forecast.counterRisk<<",\"deathChance\":"<<forecast.deathChance<<",\"killChance\":"<<forecast.killChance
            <<",\"guaranteedKill\":"<<AIStrategy::CanGuaranteeKill(army,source,defender,target)
            <<",\"defender\":"<<J(LlmUnitId(defender))<<",\"defenderHp\":"<<defender->hp
            <<",\"stackCount\":"<<target->armyCount<<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(target)
            <<",\"sourceAfterCounter\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counter)))
            <<",\"sourceAfterCounterRisk\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counterRisk)));
        if(AIStrategy::IsRemote(army))o<<",\"afterFireSafety\":{"<<SafetyFields(source,army,true)<<'}';
        o<<'}';
        if(army->basicAbilities->canOccupy&&source->info.sea==target->info.sea)
            o<<",\"sourceIfOccupying\":"<<Defense(tactics.Assess(source,army));
        return o.str();
    }
    int StrategicValue(CArea *a){return std::max(0,CActionAssist::Instance()->calcAreaValue(a)-LlmAreaPriority(a));}
    std::map<ArmyDef*,std::string> definitionTexts;
    const std::string &DefinitionText(ArmyDef *d){auto found=definitionTexts.find(d);if(found==definitionTexts.end())found=definitionTexts.emplace(d,Def(d)).first;return found->second;}
    int Definition(ArmyDef *d){const auto &value=DefinitionText(d);auto i=std::find(definitions.begin(),definitions.end(),value);if(i!=definitions.end())return static_cast<int>(i-definitions.begin());definitions.push_back(value);return static_cast<int>(definitions.size()-1);}
    std::string LegalCards(int target,int unit=-1){
        std::ostringstream out;out<<'[';bool comma=false;
        for(auto id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)){
"######],
        after: r######"        const auto forecast=AIStrategy::ForecastCombat(source,source,army,target,defender,army->hp,defender->hp);
        std::ostringstream o;o<<",\"combat\":{\"damage\":"<<forecast.damage<<",\"counter\":"<<forecast.counter
            <<",\"counterRisk\":"<<forecast.counterRisk<<",\"deathChance\":"<<forecast.deathChance<<",\"killChance\":"<<forecast.killChance
            <<",\"guaranteedKill\":"<<AIStrategy::CanGuaranteeKill(army,source,defender,target)
            <<",\"defender\":"<<J(LlmUnitId(defender))<<",\"defenderHp\":"<<defender->hp
            <<",\"stackCount\":"<<target->armyCount<<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(target)
            <<",\"sourceAfterCounter\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counter)))
            <<",\"sourceAfterCounterRisk\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counterRisk)));
        if(AIStrategy::IsRemote(army))o<<",\"afterFireSafety\":{"<<SafetyFields(source,army,true)<<'}';
        o<<'}';
        if(CanArmyAdvanceAfterCombat(source,target,army))
            o<<",\"sourceIfOccupying\":"<<Defense(tactics.Assess(source,army));
        return o.str();
    }
    int StrategicValue(CArea *a){return std::max(0,CActionAssist::Instance()->calcAreaValue(a)-LlmAreaPriority(a));}
    std::map<ArmyDef*,std::string> definitionTexts;
    const std::string &DefinitionText(ArmyDef *d){auto found=definitionTexts.find(d);if(found==definitionTexts.end())found=definitionTexts.emplace(d,Def(d)).first;return found->second;}
    int Definition(ArmyDef *d){const auto &value=DefinitionText(d);auto i=std::find(definitions.begin(),definitions.end(),value);if(i!=definitions.end())return static_cast<int>(i-definitions.begin());definitions.push_back(value);return static_cast<int>(definitions.size()-1);}
    std::string LegalCards(int target,int unit=-1){
        std::ostringstream out;out<<'[';bool comma=false;
        for(auto id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)){
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmTactics.cpp",
        before: &[r######"            }
            const bool inRange = ability->UsesCombatRadius()
                ? AIStrategy::PlanningAttackReach(army->country,army,position,target)
                : ability->targetingMode == ARMY_TARGET_RANGE
                    ? std::binary_search(rangedTargets.begin(),rangedTargets.end(),id)
                    : g_Scene.CheckAdjacent(position->id,id);
            if (!inRange) continue;
            if (!threat.attack || left > threat.movement ||
                (left == threat.movement && GetAreaAttackBonus(position) > GetAreaAttackBonus(threat.position))) {
                threat.attack = true; threat.position = position; threat.movement = left;
                threat.occupyAfterAttack = occupation && ability->canOccupy &&
                    !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
                    position->info.sea == target->info.sea && EmptyEntry(army,target);
            }
        }
    }
    for (auto &entry : best) {
        auto &threat = entry.second;
        if (!threat.attack && !threat.enterEmpty) continue;
        if (!threat.position) threat.position = reach.source;
        threats[entry.first].push_back(threat);
    }
}
"######],
        after: r######"            }
            const bool inRange = ability->UsesCombatRadius()
                ? AIStrategy::PlanningAttackReach(army->country,army,position,target)
                : ability->targetingMode == ARMY_TARGET_RANGE
                    ? std::binary_search(rangedTargets.begin(),rangedTargets.end(),id)
                    : g_Scene.CheckAdjacent(position->id,id);
            if (!inRange) continue;
            if (!threat.attack || left > threat.movement ||
                (left == threat.movement && GetAreaAttackBonus(position) > GetAreaAttackBonus(threat.position))) {
                threat.attack = true; threat.position = position; threat.movement = left;
                threat.occupyAfterAttack = occupation &&
                    !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff <= 0 &&
                    CanArmyAdvanceAfterCombat(position,target,army) && EmptyEntry(army,target);
            }
        }
    }
    for (auto &entry : best) {
        auto &threat = entry.second;
        if (!threat.attack && !threat.enterEmpty) continue;
        if (!threat.position) threat.position = reach.source;
        threats[entry.first].push_back(threat);
    }
}
"######,
    },
];
