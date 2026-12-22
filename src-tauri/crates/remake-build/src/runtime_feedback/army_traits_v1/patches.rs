pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r#####"        code/basicElements/GameUseCard.cpp
        code/basicElements/AreaArmy.cpp
        code/basicElements/ArmyDefs.cpp
        code/basicElements/CGameSettings.cpp
        code/basicElements/CObjectDef.cpp
        code/basicElements/CardDefs.cpp
"#####],
        after: r#####"        code/basicElements/GameUseCard.cpp
        code/basicElements/AreaArmy.cpp
        code/basicElements/ArmyDefs.cpp
        code/ArmyTraits.cpp
        code/basicElements/CGameSettings.cpp
        code/basicElements/CObjectDef.cpp
        code/basicElements/CardDefs.cpp
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####" * and are excluded from this license.
 */
#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####" * and are excluded from this license.
 */
#include "easytech.h"
#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"                        static_cast<double>(GetArmyMatchupDamageMultiplier(
                                army->basicAbilities, target->basicAbilities));
    damageRate *= GetGlobalArmyCombatMultiplier(army->basicAbilities, target->basicAbilities, false);
    if (targetArea->installationType == RADAR) {
        damageRate *= army->basicAbilities->radarDamageMultiplier;
    }
"#####],
        after: r#####"                        static_cast<double>(GetArmyMatchupDamageMultiplier(
                                army->basicAbilities, target->basicAbilities));
    damageRate *= GetGlobalArmyCombatMultiplier(army->basicAbilities, target->basicAbilities, false);
    damageRate *= GetArmyWaterAttackMultiplier(army->basicAbilities, target->basicAbilities, targetArea);
    if (targetArea->installationType == RADAR) {
        damageRate *= army->basicAbilities->radarDamageMultiplier;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        const double mean = (minimum + maximum) * 0.5;
        result.damage = static_cast<int>(mean * (target->installationType == ANTIAIRCRAFT ? 1.5 :
                target->installationType == RADAR ? 2.5 : 5.0));
    } else {
        int attack, defence, counterAttack, counterDefence;
        float rate, counterRate;
"#####],
        after: r#####"        const double mean = (minimum + maximum) * 0.5;
        result.damage = static_cast<int>(mean * (target->installationType == ANTIAIRCRAFT ? 1.5 :
                target->installationType == RADAR ? 2.5 : 5.0));
        result.damage = static_cast<int>(result.damage *
            GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target));
    } else {
        int attack, defence, counterAttack, counterDefence;
        float rate, counterRate;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            result.counter = MeanDamage(defender, counterAttack, defence, army->GetNumDices(), counterRate);
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defender->hp)
                result.counter = std::min(1000000, result.counter * 2);
        }
    }
"#####],
        after: r#####"        if (fight.canCounter && ability->stackSplashFalloff <= 0.0f) {
            result.counter = MeanDamage(defender, counterAttack, defence, army->GetNumDices(), counterRate);
            if (target->installationType == FORT && ability->fortSecondAttack &&
                defender->basicAbilities->attackClass != ARMY_ATTACK_ROCKET && result.damage < defender->hp &&
                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender))
                result.counter = std::min(1000000, result.counter * 2);
        }
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0.0f) {
        for (int i = 1; i < target->armyCount; ++i) {
            const float rate = std::max(0.0f, 1.0f - i / ability->stackSplashFalloff);
            result.gain += DamageValue(target->GetArmy(i), static_cast<int>(result.damage * rate));
        }
    }
    if (ability->adjacentSplashPercent > 0) {
"#####],
        after: r#####"    if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0.0f) {
        for (int i = 1; i < target->armyCount; ++i) {
            const float rate = std::max(0.0f, 1.0f - i / ability->stackSplashFalloff);
            CArmy *victim = target->GetArmy(i);
            const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, target) /
                GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
            result.gain += DamageValue(victim, static_cast<int>(result.damage * rate * waterRate));
        }
    }
    if (ability->adjacentSplashPercent > 0) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"            if (area == nullptr || !area->info.enable || area == position || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                if (area == source && area->GetArmy(j) == army) continue;
                const int value = DamageValue(area->GetArmy(j), splash);
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
"#####],
        after: r#####"            if (area == nullptr || !area->info.enable || area == position || area == target) continue;
            for (int j = 0; j < area->armyCount; ++j) {
                if (area == source && area->GetArmy(j) == army) continue;
                CArmy *victim = area->GetArmy(j);
                const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, area) /
                    GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                const int value = DamageValue(victim, static_cast<int>(splash * waterRate));
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    const auto key = std::make_pair(country, target->id);
    auto found = g_incomingPower.find(key);
    if (found != g_incomingPower.end()) return found->second;
    std::map<int, int> sources;
    for (int neighbor : GetIncomingAdjacentAreaIDs(&g_Scene, target->id)) {
        CArea *via = g_Scene.GetArea(neighbor);
        if (via == nullptr || !via->info.enable) continue;
        if (IsIncomingEnemy(country, via)) sources[neighbor] = 0;
        if (via->armyCount != 0 || via->info.sea != target->info.sea) continue;
        for (int from : GetIncomingAdjacentAreaIDs(&g_Scene, neighbor)) {
            CArea *enemy = g_Scene.GetArea(from);
            if (!IsIncomingEnemy(country, enemy) || !enemy->info.enable ||
                !CanCountryOccupyTerritory(enemy->country, via->country, true)) continue;
            const int cost = GetAreaTransitionMovementCost(from, neighbor) +
                             GetAreaTransitionMovementCost(neighbor, target->id);
            auto old = sources.find(from);
            if (old == sources.end() || cost < old->second) sources[from] = cost;
        }
    }
    int power = 0;
"#####],
        after: r#####"    const auto key = std::make_pair(country, target->id);
    auto found = g_incomingPower.find(key);
    if (found != g_incomingPower.end()) return found->second;
    std::map<int, std::vector<int>> sources;
    for (int neighbor : GetIncomingAdjacentAreaIDs(&g_Scene, target->id)) {
        CArea *via = g_Scene.GetArea(neighbor);
        if (via == nullptr || !via->info.enable) continue;
        if (IsIncomingEnemy(country, via)) sources[neighbor] = {-1};
        if (via->armyCount != 0) continue;
        for (int from : GetIncomingAdjacentAreaIDs(&g_Scene, neighbor)) {
            CArea *enemy = g_Scene.GetArea(from);
            if (!IsIncomingEnemy(country, enemy) || !enemy->info.enable ||
                !CanCountryOccupyTerritory(enemy->country, via->country, true)) continue;
            auto &routes = sources[from];
            if (routes.empty() || routes.front() != -1) routes.push_back(neighbor);
        }
    }
    int power = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        for (int i = 0; i < enemy->armyCount; ++i) {
            CArmy *army = enemy->GetArmy(i);
            if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0 || army->IsTransport()) continue;
            if (entry.second > army->basicAbilities->movement) continue;
            if (entry.second > 0 && (army->IsNavy() != target->info.sea)) continue;
            power += ArmyPower(army) * (entry.second > 0 ? 3 : 4) / 4;
        }
    }
    g_incomingPower.emplace(key, power);
"#####],
        after: r#####"        for (int i = 0; i < enemy->armyCount; ++i) {
            CArmy *army = enemy->GetArmy(i);
            if (army == nullptr || army->basicAbilities == nullptr || army->hp <= 0 || army->IsTransport()) continue;
            int cost = INT_MAX;
            for (int viaId : entry.second) {
                if (viaId == -1) { cost = 0; break; }
                CArea *via = g_Scene.GetArea(viaId);
                const bool sailor = army->basicAbilities->CanSailWithoutTransport();
                if (!sailor && (via->info.sea != target->info.sea || army->IsNavy() != target->info.sea)) continue;
                cost = std::min(cost, GetArmyTransitionMovementCost(army, enemy->id, viaId) +
                    GetArmyTransitionMovementCost(army, viaId, target->id));
            }
            if (cost > army->basicAbilities->movement) continue;
            power += ArmyPower(army) * (cost > 0 ? 3 : 4) / 4;
        }
    }
    g_incomingPower.emplace(key, power);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistBuyCard.cpp",
        before: &[r#####"            }

            if (g_NationInfo.canUseCard[CARRIER_CARD] && nearSea && !area->info.sea &&
                AIStrategy::IsLandCombat(army)) {
                CardDef *card = CObjectDef::Instance()->GetCardDef(CARRIER_CARD, curCountry);
                int benefit = 100 + this->totalSeaAreaCount * 4 + enemyHp / 3 + unitValue / 5;
                if (card != nullptr &&
"#####],
        after: r#####"            }

            if (g_NationInfo.canUseCard[CARRIER_CARD] && nearSea && !area->info.sea &&
                AIStrategy::IsLandCombat(army) && !army->basicAbilities->CanSailWithoutTransport()) {
                CardDef *card = CObjectDef::Instance()->GetCardDef(CARRIER_CARD, curCountry);
                int benefit = 100 + this->totalSeaAreaCount * 4 + enemyHp / 3 + unitValue / 5;
                if (card != nullptr &&
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistTools.cpp",
        before: &[r#####"                : AIStrategy::CanPlanMoveTo(current, next, ArmyIndex, AreaID);
            const bool canAttack = !canMove && g_Scene.CheckAttackableFrom(AreaID, current, next, ArmyIndex);
            if (!canMove && !canAttack) continue;
            const int nextCost = cost + (canMove ? GetAreaTransitionMovementCost(current, next) : 1);
            if (visited[next] == generation && costs[next] <= nextCost) continue;
            visited[next] = generation;
            costs[next] = nextCost;
"#####],
        after: r#####"                : AIStrategy::CanPlanMoveTo(current, next, ArmyIndex, AreaID);
            const bool canAttack = !canMove && g_Scene.CheckAttackableFrom(AreaID, current, next, ArmyIndex);
            if (!canMove && !canAttack) continue;
            const int nextCost = cost + (canMove ? GetArmyTransitionMovementCost(army, current, next) : 1);
            if (visited[next] == generation && costs[next] <= nextCost) continue;
            visited[next] = generation;
            costs[next] = nextCost;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"    }
    int budget = futureTurn ? Army->basicAbilities->movement : Army->movement;
    CArea *pathArea = g_Scene.GetArea(StartAreaID);
    if (futureTurn && pathArea != nullptr && pathArea->info.sea && !Army->IsNavy()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                attacker != nullptr ? attacker->name : "others");
        budget = transport != nullptr ? transport->movement : 1;
    }
    if (budget < GetAreaTransitionMovementCost(StartAreaID, TargetAreaID))
        return false;

    if ((armyArea->country->ai || (attacker != nullptr && attacker->ai)) &&
"#####],
        after: r#####"    }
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
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r#####"        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
        CArea *target = g_Scene.GetArea(next);
        const int cost = GetAreaTransitionMovementCost(areaId, next);
        int value = AIStrategy::MoveValue(source, target, army, cost);
        value += 80 + std::min(360, this->targetNodeType * 40);
        add(next, value, false);
"#####],
        after: r#####"        const int next = this->searchNodeByID(areaId, armyIndex);
        if (next < 0 || !g_Scene.CheckMoveable(areaId, next, armyIndex)) return;
        CArea *target = g_Scene.GetArea(next);
        const int cost = GetArmyTransitionMovementCost(army, areaId, next);
        int value = AIStrategy::MoveValue(source, target, army, cost);
        value += 80 + std::min(360, this->targetNodeType * 40);
        add(next, value, false);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AreaMovementCost.h",
        before: &[r#####"
int GetAreaEntryMovementCost(int areaId);
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId);
int GetAreaPathMovementCost(const std::vector<int>& path);
struct CArea;
int GetAreaUnitCapacity(int areaId);
int GetAreaAttackBonus(const CArea *area);
"#####],
        after: r#####"
int GetAreaEntryMovementCost(int areaId);
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId);
struct CArmy;
int GetArmyTransitionMovementCost(const CArmy *army, int fromAreaId, int toAreaId);
int GetAreaPathMovementCost(const std::vector<int>& path);
int GetAreaPathMovementCost(const std::vector<int>& path, const CArmy *army);
struct CArea;
int GetAreaUnitCapacity(int areaId);
int GetAreaAttackBonus(const CArea *area);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r#####"
#include "easytech.h"
#include "../AreaMovementCost.h"

int GetAreaOccupiedUnitCount(const CArea *area) {
    if (area == nullptr) return 0;
"#####],
        after: r#####"
#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"

int GetAreaOccupiedUnitCount(const CArea *area) {
    if (area == nullptr) return 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r#####"    if (targetArea->country != nullptr) {
        commander = targetArea->country->GetCommanderName();
    }
    int moveCost = GetAreaPathMovementCost(movePath);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
"#####],
        after: r#####"    if (targetArea->country != nullptr) {
        commander = targetArea->country->GetCommanderName();
    }
    int moveCost = GetAreaPathMovementCost(movePath, pArmy);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r#####"        this->RemoveArmy(pArmy);
        targetArea->SetMoveInArmy(this, pArmy, willOccupy, willComplain, commander);

        if (targetArea->info.sea && !this->info.sea && !pArmy->IsNavy()) {
            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, pArmy->country != nullptr ? pArmy->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
"#####],
        after: r#####"        this->RemoveArmy(pArmy);
        targetArea->SetMoveInArmy(this, pArmy, willOccupy, willComplain, commander);

        if (targetArea->info.sea && !this->info.sea && !pArmy->IsNavy() &&
            !pArmy->basicAbilities->CanSailWithoutTransport()) {
            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, pArmy->country != nullptr ? pArmy->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r#####"
    if (!this->info.sea && armyIn->IsNavy()) return false;

    if (this->info.sea && (!armyIn->IsNavy()) && (!armyIn->HasCard(CARRIER))) return false;
    int i, TroopCount = 0, NavyCount = 0;
    for (i = 0; i < this->armyCount; i++) {
        CArmy *army = this->GetArmy(i);
"#####],
        after: r#####"
    if (!this->info.sea && armyIn->IsNavy()) return false;

    if (this->info.sea && !armyIn->IsNavy() && !armyIn->HasCard(CARRIER) &&
        !(armyIn->basicAbilities != nullptr && armyIn->basicAbilities->CanSailWithoutTransport())) return false;
    int i, TroopCount = 0, NavyCount = 0;
    for (i = 0; i < this->armyCount; i++) {
        CArmy *army = this->GetArmy(i);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r#####"}

bool CArea::LostArmyStrength(int armyIndex, int damage) {

    if (armyIndex < this->armyCount && this->army[armyIndex] != nullptr &&
        this->army[armyIndex]->LostStrength(damage)) {
"#####],
        after: r#####"}

bool CArea::LostArmyStrength(int armyIndex, int damage) {
    CArmy *damagedArmy = this->GetArmy(armyIndex);
    const int previousHp = damagedArmy != nullptr ? damagedArmy->hp : 0;
    damage = ArmyRetreatScope::AdjustDamage(this, damagedArmy, damage);

    if (armyIndex < this->armyCount && this->army[armyIndex] != nullptr &&
        this->army[armyIndex]->LostStrength(damage)) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r#####"        }
        return true;
    } else {
        return false;
    }
}
"#####],
        after: r#####"        }
        return true;
    } else {
        if (damagedArmy != nullptr && damagedArmy->hp < previousHp)
            ArmyRetreatScope::Record(this, damagedArmy);
        return false;
    }
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r#####"    army->airForce = QueryArmyAbilityBool(element, "airforce", army->airForce);
    army->airForce = QueryArmyAbilityBool(element, "airunit", army->airForce);
    army->transportUnit = QueryArmyAbilityBool(element, "transportunit", army->transportUnit);
    army->combatRadius = QueryClampedFloat(
            element, "combatradius", army->combatRadius, 0.0f, 5000.0f);
    army->combatRadiusTechBonus = QueryClampedFloat(
"#####],
        after: r#####"    army->airForce = QueryArmyAbilityBool(element, "airforce", army->airForce);
    army->airForce = QueryArmyAbilityBool(element, "airunit", army->airForce);
    army->transportUnit = QueryArmyAbilityBool(element, "transportunit", army->transportUnit);
    army->sailor = QueryArmyAbilityBool(element, "sailor", false);
    army->sailorWaterAttackBonus = QueryClampedFloat(element, "sailorwaterattackbonus", 25.0f, 0.0f, 1000.0f);
    army->mobileRetreat = QueryArmyAbilityBool(element, "mobileretreat", false);
    army->crossCountry = QueryArmyAbilityBool(element, "crosscountry", false);
    army->combatRadius = QueryClampedFloat(
            element, "combatradius", army->combatRadius, 0.0f, 5000.0f);
    army->combatRadiusTechBonus = QueryClampedFloat(
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r#####"#include <algorithm>
#include <cctype>
#include <cstdint>
#include <cstring>
#include <string>
#include <unordered_map>
"#####],
        after: r#####"#include <algorithm>
#include <cctype>
#include <cstdint>
#include <climits>
#include <cstring>
#include <string>
#include <unordered_map>
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r#####"}

void CArmy::AddExp(int Exp) {
    this->exp += Exp;

    if (this->level >= MAX_ARMY_LEVEL )
        return;
"#####],
        after: r#####"}

void CArmy::AddExp(int Exp) {
    if (Exp > 0 && this->exp > INT_MAX - Exp) this->exp = INT_MAX;
    else this->exp += Exp;

    if (this->level >= MAX_ARMY_LEVEL )
        return;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r#####"        this->imageUnitbaseGrey[armyCount - 1]->RenderEx(x, y, 0.0f, scale, scale);
        army_image->SetColor(color, -1);
        army_image->RenderEx(x, y - tmp[armyCount-1] * scale, 0.0f, direction * scale, scale);
        if ( sea && !army->IsNavy() ){
            if (this->imageMarkCarriersNew.find(armyType) == this->imageMarkCarriersNew.end()){
                armyType = INFANTRY;
            }
"#####],
        after: r#####"        this->imageUnitbaseGrey[armyCount - 1]->RenderEx(x, y, 0.0f, scale, scale);
        army_image->SetColor(color, -1);
        army_image->RenderEx(x, y - tmp[armyCount-1] * scale, 0.0f, direction * scale, scale);
        if ( sea && !army->IsNavy() && !army->CanSailWithoutTransport() ){
            if (this->imageMarkCarriersNew.find(armyType) == this->imageMarkCarriersNew.end()){
                armyType = INFANTRY;
            }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r#####"            }
        }
        if (this->imageArmies[armyType].find(spriteName) != this->imageArmies[armyType].end()) {
            if (sea && !army->IsNavy()) {
                return this->imageCarrier;
            }
            return this->imageArmies[armyType][spriteName];
"#####],
        after: r#####"            }
        }
        if (this->imageArmies[armyType].find(spriteName) != this->imageArmies[armyType].end()) {
            if (sea && !army->IsNavy() && !army->CanSailWithoutTransport()) {
                return this->imageCarrier;
            }
            return this->imageArmies[armyType][spriteName];
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r#####"    }
    bool isSeaTroop = army->IsNavy();

    if (sea && !isSeaTroop){

        return this->imageCarrier;
    }
"#####],
        after: r#####"    }
    bool isSeaTroop = army->IsNavy();

    if (sea && !isSeaTroop && !army->CanSailWithoutTransport()){

        return this->imageCarrier;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightAssist.cpp",
        before: &[r#####"#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../NativeLog.h"
#include "../DiplomacySystem.h"
"#####],
        after: r#####"#include "easytech.h"
#include "../ArmyTraits.h"
#include "../AreaMovementCost.h"
#include "../NativeLog.h"
#include "../DiplomacySystem.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightAssist.cpp",
        before: &[r#####"    dmgRate *= startArmy->basicAbilities->attackMultiplier;
    dmgRate *= targetArmy->basicAbilities->receivedDamageMultiplier;
    dmgRate *= GetGlobalArmyCombatMultiplier(startArmy->basicAbilities, targetArmy->basicAbilities, false);
    dmgRate *= GetArmyMatchupDamageMultiplier(startArmy->basicAbilities,
                                              targetArmy->basicAbilities);
    if (targetArea->installationType == RADAR) {
"#####],
        after: r#####"    dmgRate *= startArmy->basicAbilities->attackMultiplier;
    dmgRate *= targetArmy->basicAbilities->receivedDamageMultiplier;
    dmgRate *= GetGlobalArmyCombatMultiplier(startArmy->basicAbilities, targetArmy->basicAbilities, false);
    dmgRate *= GetArmyWaterAttackMultiplier(startArmy->basicAbilities, targetArmy->basicAbilities, targetArea);
    dmgRate *= GetArmyMatchupDamageMultiplier(startArmy->basicAbilities,
                                              targetArmy->basicAbilities);
    if (targetArea->installationType == RADAR) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightAssist.cpp",
        before: &[r#####"    dmgRate *= targetArmy->basicAbilities->attackMultiplier;
    dmgRate *= startArmy->basicAbilities->receivedDamageMultiplier;
    dmgRate *= GetGlobalArmyCombatMultiplier(targetArmy->basicAbilities, startArmy->basicAbilities, true);
    dmgRate *= GetArmyMatchupDamageMultiplier(targetArmy->basicAbilities,
                                              startArmy->basicAbilities);
    return std::make_tuple(extraAtk, defense, dmgRate);
"#####],
        after: r#####"    dmgRate *= targetArmy->basicAbilities->attackMultiplier;
    dmgRate *= startArmy->basicAbilities->receivedDamageMultiplier;
    dmgRate *= GetGlobalArmyCombatMultiplier(targetArmy->basicAbilities, startArmy->basicAbilities, true);
    dmgRate *= GetArmyWaterAttackMultiplier(targetArmy->basicAbilities, startArmy->basicAbilities, startArea);
    dmgRate *= GetArmyMatchupDamageMultiplier(targetArmy->basicAbilities,
                                              startArmy->basicAbilities);
    return std::make_tuple(extraAtk, defense, dmgRate);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"#include "easytech.h"
#include "../NativeLog.h"
#include "../DiplomacySystem.h"
#include "../FogOfWar.h"
#include "../../simulation/SimulationRuntime.h"
"#####],
        after: r#####"#include "easytech.h"
#include "../NativeLog.h"
#include "../ArmyTraits.h"
#include "../DiplomacySystem.h"
#include "../FogOfWar.h"
#include "../../simulation/SimulationRuntime.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"    if (this->canCounter){
        this->startArmyReceiveDamage = starterReceiveDmg - this->startArmyNumDices1 * this->startArmyDefence;

        this->startArmyReceiveDamage *= counterDmgRate;
        if ( this->startArmyReceiveDamage <= 0 ){
            this->startArmyReceiveDamage = 1;
        }
"#####],
        after: r#####"    if (this->canCounter){
        this->startArmyReceiveDamage = starterReceiveDmg - this->startArmyNumDices1 * this->startArmyDefence;

        this->startArmyReceiveDamage = ScaleArmyCombatDamage(this->startArmyReceiveDamage, counterDmgRate);
        if ( this->startArmyReceiveDamage <= 0 ){
            this->startArmyReceiveDamage = 1;
        }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"                                                   this->startArmyDices);
    this->targetArmyReceiveDamage = targetReceiveDmg - this->targetArmyDefence * this->targetArmyNumDices1;

    this->targetArmyReceiveDamage *= atkDmgRate;
    if ( this->targetArmyReceiveDamage <= 0 ){
        this->targetArmyReceiveDamage = 1;
    }
"#####],
        after: r#####"                                                   this->startArmyDices);
    this->targetArmyReceiveDamage = targetReceiveDmg - this->targetArmyDefence * this->targetArmyNumDices1;

    this->targetArmyReceiveDamage = ScaleArmyCombatDamage(this->targetArmyReceiveDamage, atkDmgRate);
    if ( this->targetArmyReceiveDamage <= 0 ){
        this->targetArmyReceiveDamage = 1;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"        WriteNativeLog("Fight", "ApplyResult blocked missing target=%d", this->targetAreaId);
        return;
    }
    if ( this->airStrikeType == 0 ){
        if (!this->battleStarted) {
            WriteNativeLog("Fight", "ApplyResult blocked before battleStarted start=%d target=%d",
"#####],
        after: r#####"        WriteNativeLog("Fight", "ApplyResult blocked missing target=%d", this->targetAreaId);
        return;
    }
    ArmyRetreatScope retreat(*this);
    if ( this->airStrikeType == 0 ){
        if (!this->battleStarted) {
            WriteNativeLog("Fight", "ApplyResult blocked before battleStarted start=%d target=%d",
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"                CArmy *damagedArmy = targetArea->GetArmy(armyIndex);
                if (damagedArmy == nullptr || damagedArmy->basicAbilities == nullptr) continue;
                float rate = std::max(0.0f, 1.0f - static_cast<float>(armyIndex) / falloff);
                int damage = static_cast<int>(this->targetArmyReceiveDamage * rate);
                if (armyIndex == 0) firstDamage = damage;
                if (damage <= 0) continue;
                int damagedArmyType = damagedArmy->basicAbilities->id;
                damage = std::min(damage, damagedArmy->hp);
                totalDamage += damage;
                if (targetArea->LostArmyStrength(armyIndex, damage) &&
                    startArea->country != nullptr) {
                    startArea->country->AddDestroy(damagedArmyType);
"#####],
        after: r#####"                CArmy *damagedArmy = targetArea->GetArmy(armyIndex);
                if (damagedArmy == nullptr || damagedArmy->basicAbilities == nullptr) continue;
                float rate = std::max(0.0f, 1.0f - static_cast<float>(armyIndex) / falloff);
                int damage = ScaleArmyCombatDamage(this->targetArmyReceiveDamage, rate);
                if (armyIndex == 0) firstDamage = damage;
                if (damage <= 0) continue;
                int damagedArmyType = damagedArmy->basicAbilities->id;
                totalDamage += std::min(ArmyRetreatScope::AdjustDamage(targetArea, damagedArmy, damage), damagedArmy->hp);
                if (targetArea->LostArmyStrength(armyIndex, damage) &&
                    startArea->country != nullptr) {
                    startArea->country->AddDestroy(damagedArmyType);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"                                            startAbility->adjacentSplashPercent);
            this->startArmySecondAttack = false;
            this->targetArmySecondAttack = false;
            this->RenderAttackResults(startArea, targetArea);
            return;
        }
"#####],
        after: r#####"                                            startAbility->adjacentSplashPercent);
            this->startArmySecondAttack = false;
            this->targetArmySecondAttack = false;
            retreat.Apply();
            this->RenderAttackResults(startArea, targetArea);
            return;
        }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"            }
            targetArmyId = tmp_army->basicAbilities->id;

            if (targetArea->LostArmyStrength( i, this->targetArmyReceiveDamage * (1 - (float)i / 5.0f)) ) {

                if (this->airStrikeCountry != nullptr) {
                    this->airStrikeCountry->AddDestroy(targetArmyId);
"#####],
        after: r#####"            }
            targetArmyId = tmp_army->basicAbilities->id;

            if (targetArea->LostArmyStrength(i, ScaleArmyCombatDamage(this->targetArmyReceiveDamage, 1 - (float)i / 5.0f))) {

                if (this->airStrikeCountry != nullptr) {
                    this->airStrikeCountry->AddDestroy(targetArmyId);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#####"        }
    }

    this->RenderAttackResults(startArea, targetArea);
}

"#####],
        after: r#####"        }
    }

    retreat.Apply();
    this->RenderAttackResults(startArea, targetArea);
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnBegin.cpp",
        before: &[r#####"        }

        army_tmp->TurnBegin();
        if (this->info.sea && !army_tmp->IsNavy()){

            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, army_tmp->country != nullptr ? army_tmp->country->name : "others");
"#####],
        after: r#####"        }

        army_tmp->TurnBegin();
        if (this->info.sea && !army_tmp->IsNavy() &&
            !(army_tmp->basicAbilities != nullptr && army_tmp->basicAbilities->CanSailWithoutTransport())){

            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, army_tmp->country != nullptr ? army_tmp->country->name : "others");
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"    if (nextArea->armyCount > 0 && nextArea->country != startArea->country)
        return false;
    if (nextArea->info.sea)
        return army->IsNavy();
    return nextArea->country == startArea->country || nextArea->armyCount <= 0;
}

"#####],
        after: r#####"    if (nextArea->armyCount > 0 && nextArea->country != startArea->country)
        return false;
    if (nextArea->info.sea)
        return army->IsNavy() || (army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport());
    return nextArea->country == startArea->country || nextArea->armyCount <= 0;
}

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"    if (startArea == nullptr || currentArea == nullptr || nextArea == nullptr || army == nullptr ||
        !startArea->info.enable || !currentArea->info.enable || !nextArea->info.enable)
        return false;
    if (currentArea->id != startAreaId && nextArea->info.sea && !army->IsNavy())
        return false;
    return CActionAssist::Instance()->aiCheckMoveable(currentArea->id, nextArea->id, armyIndex,
                                                      startAreaId);
"#####],
        after: r#####"    if (startArea == nullptr || currentArea == nullptr || nextArea == nullptr || army == nullptr ||
        !startArea->info.enable || !currentArea->info.enable || !nextArea->info.enable)
        return false;
    if (currentArea->id != startAreaId && nextArea->info.sea && !army->IsNavy() &&
        !(army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport()))
        return false;
    return CActionAssist::Instance()->aiCheckMoveable(currentArea->id, nextArea->id, armyIndex,
                                                      startAreaId);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            const int entryCost = GetAreaTransitionMovementCost(current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (search.Distance(next) >= 0 && search.Distance(next) <= nextCost) continue;
"#####],
        after: r#####"        for (int index = 0; index < scene->GetNumAdjacentAreas(current); ++index) {
            const int next = scene->GetAdjacentAreaID(current, index);
            if (next < 0 || next >= areaCount) continue;
            const int entryCost = GetArmyTransitionMovementCost(army, current, next);
            if (entryCost > army->movement - cost) continue;
            const int nextCost = cost + entryCost;
            if (search.Distance(next) >= 0 && search.Distance(next) <= nextCost) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"}

int GetAreaPathMovementCost(const std::vector<int>& path) {
    if (path.empty()) return -1;
    int total = 0;
    for (size_t index = 0; index < path.size(); ++index) {
"#####],
        after: r#####"}

int GetAreaPathMovementCost(const std::vector<int>& path) {
    return GetAreaPathMovementCost(path, nullptr);
}

int GetAreaPathMovementCost(const std::vector<int>& path, const CArmy *army) {
    if (path.empty()) return -1;
    int total = 0;
    for (size_t index = 0; index < path.size(); ++index) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r#####"        if (!area || !area->info.enable) return -1;
        if (index == 0) continue;
        if (!g_Scene.CheckAdjacent(path[index - 1], id)) return -1;
        const int cost = GetAreaTransitionMovementCost(path[index - 1], id);
        if (cost < 1 || cost > INT_MAX - total) return -1;
        total += cost;
    }
"#####],
        after: r#####"        if (!area || !area->info.enable) return -1;
        if (index == 0) continue;
        if (!g_Scene.CheckAdjacent(path[index - 1], id)) return -1;
        const int cost = GetArmyTransitionMovementCost(army, path[index - 1], id);
        if (cost < 1 || cost > INT_MAX - total) return -1;
        total += cost;
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r#####"int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId) {
    const auto found = AreaDirectionalMovementCosts.find({fromAreaId, toAreaId});
    return found != AreaDirectionalMovementCosts.end() ? found->second : GetAreaEntryMovementCost(toAreaId);
}

static void LoadDirectionalMovementCosts(int toAreaId, const char *text, int areaCount) {
"#####],
        after: r#####"int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId) {
    const auto found = AreaDirectionalMovementCosts.find({fromAreaId, toAreaId});
    return found != AreaDirectionalMovementCosts.end() ? found->second : GetAreaEntryMovementCost(toAreaId);
}

int GetArmyTransitionMovementCost(const CArmy *army, int fromAreaId, int toAreaId) {
    return army != nullptr && army->basicAbilities != nullptr && army->basicAbilities->crossCountry
        ? 1 : GetAreaTransitionMovementCost(fromAreaId, toAreaId);
}

static void LoadDirectionalMovementCosts(int toAreaId, const char *text, int areaCount) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Validation.cpp",
        before: &[r#####"        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->country != country ||
            (!area->info.sea && def->IsNavy()) ||
            (area->info.sea && !def->IsNavy() &&
             ((action->cards >> CARRIER) & 1) == 0)) {
            return false;
        }
"#####],
        after: r#####"        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->country != country ||
            (!area->info.sea && def->IsNavy()) ||
            (area->info.sea && !def->IsNavy() && !def->CanSailWithoutTransport() &&
             ((action->cards >> CARRIER) & 1) == 0)) {
            return false;
        }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/World.cpp",
        before: &[r#####"int ConfiguredArmyDefinitionCapacity(ArmyDef *def, int cards, CArea *area) {
    if (def == nullptr || area == nullptr ||
        (!area->info.sea && def->IsNavy()) ||
        (area->info.sea && !def->IsNavy() && ((cards >> CARRIER) & 1) == 0)) {
        return 0;
    }
    int troopCount = 0;
"#####],
        after: r#####"int ConfiguredArmyDefinitionCapacity(ArmyDef *def, int cards, CArea *area) {
    if (def == nullptr || area == nullptr ||
        (!area->info.sea && def->IsNavy()) ||
        (area->info.sea && !def->IsNavy() && !def->CanSailWithoutTransport() && ((cards >> CARRIER) & 1) == 0)) {
        return 0;
    }
    int troopCount = 0;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/World.cpp",
        before: &[r#####"    ReadConfiguredArmyComposition(area, troopCount, navyCount);
    for (CArmy *army: armies) {
        if (army == nullptr || (!area->info.sea && army->IsNavy()) ||
            (area->info.sea && !army->IsNavy() && !army->HasCard(CARRIER))) {
            return false;
        }
        troopCount += army->IsNavy() ? 0 : 1;
"#####],
        after: r#####"    ReadConfiguredArmyComposition(area, troopCount, navyCount);
    for (CArmy *army: armies) {
        if (army == nullptr || (!area->info.sea && army->IsNavy()) ||
            (area->info.sea && !army->IsNavy() && !army->HasCard(CARRIER) &&
             !(army->basicAbilities != nullptr && army->basicAbilities->CanSailWithoutTransport()))) {
            return false;
        }
        troopCount += army->IsNavy() ? 0 : 1;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech/ArmyDef.h",
        before: &[r#####"    int productionIndustryLevel;
    int fixedMaintenanceMoney = -1;
    int fixedMaintenanceIndustry = -1;
    bool IsNavy();
    bool IsAirForce();
    bool IsTransport();
"#####],
        after: r#####"    int productionIndustryLevel;
    int fixedMaintenanceMoney = -1;
    int fixedMaintenanceIndustry = -1;
    bool sailor = false;
    float sailorWaterAttackBonus = 25.0f;
    bool mobileRetreat = false;
    bool crossCountry = false;
    bool CanSailWithoutTransport() const { return sailor && domain == ARMY_DOMAIN_LAND && !airForce; }
    bool IsNavy();
    bool IsAirForce();
    bool IsTransport();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"     <<",\"radius\":"<<d->combatRadius<<",\"radiusTechBonus\":"<<d->combatRadiusTechBonus<<",\"radiusMax\":"<<d->maxCombatRadius
"#####],
        after: r#####"     <<",\"sailor\":"<<d->sailor<<",\"sailorWaterAttackBonus\":"<<d->sailorWaterAttackBonus
     <<",\"mobileRetreat\":"<<d->mobileRetreat<<",\"crossCountry\":"<<d->crossCountry
     <<",\"radius\":"<<d->combatRadius<<",\"radiusTechBonus\":"<<d->combatRadiusTechBonus<<",\"radiusMax\":"<<d->maxCombatRadius
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"    out<<",\"battlefield\":"<<view.Battlefield();
"#####],
        after: r#####"    out<<",\"traitRules\":"<<J("sailor陆军无需运输船入水，按正常移动费用扣点；sailorWaterAttackBonus是对水中陆军的额外伤害百分比。mobileRetreat受伤存活后自动撤到相邻合法己方地块，优先敌军较少方向，无路可退则不移动。crossCountry每条连接只耗1点行动力，仍遵守单向、阻断及容量限制。");
    out<<",\"battlefield\":"<<view.Battlefield();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ArmyTraits.h",
        before: &[],
        after: r#####"#pragma once
#include <vector>
#include <utility>

struct ArmyDef;
struct CArmy;
struct CArea;
struct CFight;

float GetArmyWaterAttackMultiplier(const ArmyDef *attacker, const ArmyDef *defender, const CArea *targetArea);
int ScaleArmyCombatDamage(int damage, float multiplier);
bool CanArmyRetreatFrom(CArea *source, CArmy *army);

class ArmyRetreatScope {
public:
    explicit ArmyRetreatScope(CFight &fight);
    ~ArmyRetreatScope();
    void Apply();
    ArmyRetreatScope(const ArmyRetreatScope &) = delete;
    ArmyRetreatScope &operator=(const ArmyRetreatScope &) = delete;
    static void Record(CArea *area, CArmy *army);
    static int AdjustDamage(CArea *area, CArmy *army, int damage);
private:
    static thread_local ArmyRetreatScope *current_;
    ArmyRetreatScope *previous_;
    CFight &fight_;
    float attackWaterBonus_ = 0.0f;
    float counterWaterBonus_ = 0.0f;
    float primaryMultiplier_ = 1.0f;
    float counterMultiplier_ = 1.0f;
    bool applied_ = false;
    std::vector<std::pair<CArea *, CArmy *>> damaged_;
};

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ArmyTraits.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "ArmyTraits.h"
#include "AreaMovementCost.h"
#include "NativeAdjacency.h"
#include "ConquestScenarioEvents.h"
#include "NativeLog.h"
#include "ai/AIStrategy.h"
#include "../simulation/SimulationRuntime.h"
#include <algorithm>
#include <climits>
#include <tuple>

float GetArmyWaterAttackMultiplier(const ArmyDef *attacker, const ArmyDef *defender, const CArea *targetArea) {
    if (attacker == nullptr || defender == nullptr || targetArea == nullptr ||
        !attacker->sailor || !targetArea->info.sea ||
        defender->domain != ARMY_DOMAIN_LAND || defender->airForce) return 1.0f;
    return 1.0f + attacker->sailorWaterAttackBonus / 100.0f;
}

int ScaleArmyCombatDamage(int damage, float multiplier) {
    const float scaled = damage * multiplier;
    if (scaled <= 0.0f) return 0;
    if (scaled >= static_cast<float>(INT_MAX)) return INT_MAX;
    return static_cast<int>(scaled);
}

thread_local ArmyRetreatScope *ArmyRetreatScope::current_ = nullptr;

ArmyRetreatScope::ArmyRetreatScope(CFight &fight) : previous_(current_), fight_(fight) {
    CArea *source = fight.startAreaId >= 0 ? g_Scene.GetArea(fight.startAreaId) : nullptr;
    CArea *target = g_Scene.GetArea(fight.targetAreaId);
    CArmy *startArmy = source != nullptr ? source->GetArmy(0) : nullptr;
    CArmy *targetArmy = target != nullptr ? target->GetArmy(0) : nullptr;
    ArmyDef *attacker = startArmy != nullptr ? startArmy->basicAbilities : nullptr;
    ArmyDef *defender = targetArmy != nullptr ? targetArmy->basicAbilities : nullptr;
    if ((fight.airStrikeType == 1 || fight.airStrikeType == 2) && fight.airStrikeCountry != nullptr)
        attacker = CObjectDef::Instance()->GetArmyDef(
            fight.airStrikeType == 1 ? AIRSTRIKE_ARMY : BOMBER_ARMY, fight.airStrikeCountry->name);
    attackWaterBonus_ = attacker != nullptr && attacker->sailor ? attacker->sailorWaterAttackBonus : 0.0f;
    counterWaterBonus_ = defender != nullptr && defender->sailor ? defender->sailorWaterAttackBonus : 0.0f;
    primaryMultiplier_ = GetArmyWaterAttackMultiplier(attacker, defender, target);
    counterMultiplier_ = GetArmyWaterAttackMultiplier(defender, attacker, source);
    if (fight.airStrikeType != 0 && primaryMultiplier_ != 1.0f)
        fight.targetArmyReceiveDamage = static_cast<int>(std::min(
            static_cast<double>(INT_MAX), fight.targetArmyReceiveDamage * static_cast<double>(primaryMultiplier_)));
    current_ = this;
}

int ArmyRetreatScope::AdjustDamage(CArea *area, CArmy *army, int damage) {
    if (current_ == nullptr || area == nullptr || army == nullptr ||
        army->basicAbilities == nullptr || damage <= 0) return damage;
    const bool counter = current_->fight_.airStrikeType == 0 && area->id == current_->fight_.startAreaId;
    const float bonus = counter ? current_->counterWaterBonus_ : current_->attackWaterBonus_;
    const float primary = counter ? current_->counterMultiplier_ : current_->primaryMultiplier_;
    const ArmyDef *defender = army->basicAbilities;
    const float actual = area->info.sea && defender->domain == ARMY_DOMAIN_LAND && !defender->airForce
        ? 1.0f + bonus / 100.0f : 1.0f;
    if (actual == primary) return damage;
    return std::max(1, static_cast<int>(std::min(static_cast<double>(INT_MAX),
        damage * static_cast<double>(actual) / primary)));
}

void ArmyRetreatScope::Record(CArea *area, CArmy *army) {
    if (current_ == nullptr || army == nullptr || army->basicAbilities == nullptr ||
        !army->basicAbilities->mobileRetreat) return;
    const auto hit = std::make_pair(area, army);
    if (std::find(current_->damaged_.begin(), current_->damaged_.end(), hit) == current_->damaged_.end())
        current_->damaged_.push_back(hit);
}

static std::pair<int, long long> RetreatThreat(CCountry *country, CArea *destination) {
    int units = 0;
    long long hp = 0;
    for (int id : GetIncomingAdjacentAreaIDs(&g_Scene, destination->id)) {
        CArea *area = g_Scene.GetArea(id);
        if (area == nullptr || !area->info.enable || !AIStrategy::IsIncomingEnemy(country, area)) continue;
        units += GetAreaOccupiedUnitCount(area);
        for (int i = 0; i < area->armyCount; ++i) {
            CArmy *army = area->GetArmy(i);
            if (army != nullptr) hp += std::max(0, army->hp);
        }
    }
    return {units, hp};
}

static bool CanRetreatTo(CArea *source, CArmy *army, CArea *next) {
    return next != nullptr && next != source && next->country == army->country &&
        g_Scene.CheckAdjacent(source->id, next->id) && next->CanContainArmy(army);
}

bool CanArmyRetreatFrom(CArea *source, CArmy *army) {
    if (source == nullptr || army == nullptr || army->basicAbilities == nullptr ||
        !army->basicAbilities->mobileRetreat || army->country == nullptr ||
        IsConquestScenarioArmyMovementBlocked(army, source->id)) return false;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(source->id); ++i)
        if (CanRetreatTo(source, army, g_Scene.GetAdjacentArea(source->id, i))) return true;
    return false;
}

ArmyRetreatScope::~ArmyRetreatScope() { Apply(); }

void ArmyRetreatScope::Apply() {
    if (applied_) return;
    applied_ = true;
    current_ = previous_;
    bool moved = false;
    for (const auto &hit : damaged_) {
        CArea *source = hit.first;
        CArmy *army = hit.second;
        if (source == nullptr || source->GetArmyIdx(army) < 0) continue;
        if (army->hp <= 0 || army->country == nullptr ||
            IsConquestScenarioArmyMovementBlocked(army, source->id)) continue;
        CArea *destination = nullptr;
        std::tuple<int, long long, int> best{INT_MAX, LLONG_MAX, INT_MAX};
        for (int i = 0; i < g_Scene.GetNumAdjacentAreas(source->id); ++i) {
            CArea *next = g_Scene.GetAdjacentArea(source->id, i);
            if (!CanRetreatTo(source, army, next)) continue;
            const auto threat = RetreatThreat(army->country, next);
            const auto score = std::make_tuple(threat.first, threat.second, next->id);
            if (score < best) { best = score; destination = next; }
        }
        if (destination == nullptr) continue;
        const bool participant = source->GetArmy(0) == army &&
            (source->id == fight_.startAreaId || source->id == fight_.targetAreaId);
        source->RemoveArmy(army);
        destination->SetMoveInArmy(source, army, false, false, nullptr);
        if (destination->armyMovingIn != army) continue;
        EnforceConquestScenarioArmyMovementLock(army, destination->id);
        if (source->armyCount == 0) g_Scene.AdjacentAreasEncirclement(source->id);
        if (participant) {
            fight_.startArmySecondAttack = false;
            fight_.targetArmySecondAttack = false;
        }
        moved = true;
        WriteNativeLog("ArmyTraits", "mobile retreat from=%d to=%d enemies=%d",
                       source->id, destination->id, std::get<0>(best));
    }
    if (moved && !SimulationIsActive()) g_Scene.ResetTarget();
}

"#####,
    },
];
