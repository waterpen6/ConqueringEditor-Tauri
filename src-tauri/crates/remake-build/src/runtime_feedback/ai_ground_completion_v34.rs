use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r######"# inner loops even when the Android package uses the playable Debug variant.
if(REMAKE_OPTIMIZE_GAME_RUNTIME)
    set_property(SOURCE
            code/ai/AIPlanningCache.cpp code/ai/AIPlans.cpp code/ai/AIOperations.cpp
            code/ai/AIStrategy.cpp code/ai/AICombatOdds.cpp code/ai/AIRangedSafety.cpp
            code/ai/AICampaign.cpp code/ai/AICampaignGoals.cpp code/ai/AIGoals.cpp
            code/ai/AICardPlanning.cpp code/ai/CActionAI.cpp code/ai/CActionAssistUnits.cpp
            APPEND_STRING PROPERTY COMPILE_FLAGS " -O3")
endif()

set_property(TARGET modlibeasytech APPEND_STRING PROPERTY LINK_FLAGS
        " -Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384")

if(REMAKE_JNI_STAGE_ROOT)
    set(REMAKE_STAGED_LIBRARY
            "${REMAKE_JNI_STAGE_ROOT}/${REMAKE_BUILD_VARIANT}/${ANDROID_ABI}/libmodlibeasytech.so")

    add_custom_command(TARGET modlibeasytech POST_BUILD
            COMMAND ${CMAKE_COMMAND} -E make_directory
                    "${REMAKE_JNI_STAGE_ROOT}/${REMAKE_BUILD_VARIANT}/${ANDROID_ABI}"
"######],
        after: r######"# inner loops even when the Android package uses the playable Debug variant.
if(REMAKE_OPTIMIZE_GAME_RUNTIME)
    set_property(SOURCE
            code/ai/AIPlanningCache.cpp code/ai/AIPlans.cpp code/ai/AIOperations.cpp
            code/ai/AIStrategy.cpp code/ai/AICombatOdds.cpp code/ai/AIRangedSafety.cpp
            code/ai/AICampaign.cpp code/ai/AICampaignGoals.cpp code/ai/AIGoals.cpp
            code/ai/AICardPlanning.cpp code/ai/CActionAI.cpp code/ai/CActionAssistUnits.cpp
            APPEND_STRING PROPERTY COMPILE_FLAGS " -O3")
endif()

# Keep end-to-end turn timing in GameUpdate. Detailed nested stage clocks are
# diagnostic instrumentation and are opt-in for playable APKs.
option(REMAKE_PROFILE_AI_STAGES "Measure every nested AI planning stage" OFF)
if(NOT REMAKE_PROFILE_AI_STAGES)
    set_property(SOURCE
            code/ai/AIPlanningCache.cpp code/ai/AIPlans.cpp code/ai/AIOperations.cpp
            code/ai/AIStrategy.cpp code/ai/AICombatOdds.cpp code/ai/AIRangedSafety.cpp
            code/ai/AICampaign.cpp code/ai/AICampaignGoals.cpp code/ai/AIGoals.cpp
            code/ai/AICardPlanning.cpp code/ai/CActionAI.cpp code/ai/CActionAssistUnits.cpp
            APPEND_STRING PROPERTY COMPILE_FLAGS " -DREMAKE_DISABLE_STAGE_TIMING=1")
endif()

set_property(TARGET modlibeasytech APPEND_STRING PROPERTY LINK_FLAGS
        " -Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384")

if(REMAKE_JNI_STAGE_ROOT)
    set(REMAKE_STAGED_LIBRARY
            "${REMAKE_JNI_STAGE_ROOT}/${REMAKE_BUILD_VARIANT}/${ANDROID_ABI}/libmodlibeasytech.so")

    add_custom_command(TARGET modlibeasytech POST_BUILD
            COMMAND ${CMAKE_COMMAND} -E make_directory
                    "${REMAKE_JNI_STAGE_ROOT}/${REMAKE_BUILD_VARIANT}/${ANDROID_ABI}"
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"                    continuing=priority;remaining=after.first;objective=after.second;
                }
            }
        }
        if(objective<0)continue;
        // Rank sheltered progress before exposed front cells. Otherwise all eight
        // expensive safety checks can reject the closest cells and hide a safe
        // intermediate move that still uses this turn's remaining movement.
        int exposed=0;
        if(ExpectedEnemyPower(owner,move.first)>0) {
            const auto contacts=EnemyContacts(move.first);
            if(std::any_of(contacts.begin(),contacts.end(),[](const ThreatContact &contact){return !contact.moveOnly;})) {
                exposed=2;
                CArea *stage=PlanningArea(move.first);
                if(stage->country==owner)for(int i=0;i<stage->armyCount;++i) {
                    CArmy *guard=stage->GetArmy(i);
                    if(guard&&guard->hp>0&&!IsRemote(guard)&&!guard->IsTransport()&&!guard->HasCard(COMMANDER))exposed=1;
                }
            }
        }
        candidates.emplace_back(exposed,continuing,remaining,move.second,move.first,objective);
"######],
        after: r######"                    continuing=priority;remaining=after.first;objective=after.second;
                }
            }
        }
        if(objective<0)continue;
        // Rank sheltered progress before exposed front cells. Otherwise all eight
        // expensive safety checks can reject the closest cells and hide a safe
        // intermediate move that still uses this turn's remaining movement.
        int exposed=0;
        if(ExpectedEnemyPower(owner,move.first)>0) {
            const auto &contacts=EnemyContactView(move.first);
            if(std::any_of(contacts.begin(),contacts.end(),[](const ThreatContact &contact){return !contact.moveOnly;})) {
                exposed=2;
                CArea *stage=PlanningArea(move.first);
                if(stage->country==owner)for(int i=0;i<stage->armyCount;++i) {
                    CArmy *guard=stage->GetArmy(i);
                    if(guard&&guard->hp>0&&!IsRemote(guard)&&!guard->IsTransport()&&!guard->HasCard(COMMANDER))exposed=1;
                }
            }
        }
        candidates.emplace_back(exposed,continuing,remaining,move.second,move.first,objective);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"    if(target==order->second.target)return true;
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
        if(!SustainableAttack(army,hit,army->hp))return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counter>0&&hit.killChance<0.90&&
           UnitStrategicValue(defender)*static_cast<long long>(hit.damage)*army->GetMaxStrength()<
           UnitStrategicValue(army)*static_cast<long long>(hit.counter)*defender->GetMaxStrength())return 0;
"######],
        after: r######"    if(target==order->second.target)return true;
    // Operations already enforce a two-turn approach and simulate the whole force.
    // The campaign's solo breach estimate must not veto a cooperative local attack.
    // Continuing the strategic target is rewarded by its value-based bonus below.
    return CampaignAllowsAllAt(target);
}
int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return 0;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(a!=p->second.assignments.end()&&!GroundChaseAllowed(army,g_Scene.GetArea(a->second.target)))return false;
    if(a==p->second.assignments.end()||a->second.target!=target)return 0;
    CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(target);
    if(!source||!objective)return 0;
    if(objective->armyCount>0) {
        CArmy *defender=objective->GetArmy(0);
        const auto hit=ForecastCombat(source,source,army,objective,defender,army->hp,defender->hp);
        if(!SustainableAttack(army,hit,army->hp))return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counter>0&&hit.killChance<0.90&&
           UnitStrategicValue(defender)*static_cast<long long>(hit.damage)*army->GetMaxStrength()<
           UnitStrategicValue(army)*static_cast<long long>(hit.counter)*defender->GetMaxStrength())return 0;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.h",
        before: &[r######"struct CampaignAssignment {
    int target = -1, arrival = 0;
    CampaignRole role = CampaignRole::Capture;
};
struct GroundMemory {
    bool originsKnown=false,groundActionPending=false;
    std::map<int,int> homeland;
    int sampledRound=-1,samples=0,actionRound=-1,airStrikeRound=-1,savingRound=-1;
    double meanRound=0,meanMoney=0,meanIndustry=0,roundVariance=0,moneyCovariance=0,industryCovariance=0;
    std::set<int> groundTargets;
};
struct CampaignState {
    std::string goal, enemy, extensions;
    CampaignPhase phase = CampaignPhase::Approach;
    int started = 0, reviewed = -1, lastProgress = 0, due = 0, eta = 0;
    int target = -1, stalls = 0, repairs = 0, completed = 0;
    int destination = -1;
    int avoidTarget = -1, avoidUntil = 0;
    int observedRemaining = -1, observedDistance = -1, observedEnemy = -1, observedReady = 0;
    int observedResources = -1;
"######],
        after: r######"struct CampaignAssignment {
    int target = -1, arrival = 0;
    CampaignRole role = CampaignRole::Capture;
};
struct GroundMemory {
    bool originsKnown=false,groundActionPending=false;
    std::map<int,int> homeland;
    int sampledRound=-1,samples=0,actionRound=-1,airStrikeRound=-1,savingRound=-1;
    double meanRound=0,meanMoney=0,meanIndustry=0,roundVariance=0,moneyCovariance=0,industryCovariance=0;
    std::set<int> groundTargets;
    bool acquisitionsKnown=false;
    std::map<int,int> acquired;
    int trendRound=-1;
    double lastMoney=0,lastIndustry=0,recentGrowth=0;
};
struct CampaignState {
    std::string goal, enemy, extensions;
    CampaignPhase phase = CampaignPhase::Approach;
    int started = 0, reviewed = -1, lastProgress = 0, due = 0, eta = 0;
    int target = -1, stalls = 0, repairs = 0, completed = 0;
    int destination = -1;
    int avoidTarget = -1, avoidUntil = 0;
    int observedRemaining = -1, observedDistance = -1, observedEnemy = -1, observedReady = 0;
    int observedResources = -1;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"#include "AIOperations.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../GameplayRules.h"
#include "../MedalRules.h"
#include "../ArmyTraits.h"
#include "../NativeAdjacency.h"
#include "../MapPerformance.h"
#include "../ConquestScenarioEvents.h"
#include "../UnitMaintenance.h"
#include <algorithm>
#include <cmath>
#include <set>
#include <queue>

namespace AIStrategy {
namespace {
int Cost(CCountry *country, CardDef *card, int area) {
    int money = country->GetCardPrice(card), industry = country->GetCardIndustry(card);
    if (IsGameplayConstructionCard(card)) {
        money = GameplayConstructionPrice(country, card, area, false);
        industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        money = GameplayBuildingPrice(card, area, false); industry = GameplayBuildingPrice(card, area, true);
    }
    const int industrialWeight = country->industry < country->money / 2 ? 3 : 2;
    return static_cast<int>(std::max(0LL, std::min(1000000LL, money + industry * static_cast<long long>(industrialWeight))));
"######],
        after: r######"#include "AIOperations.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../GameplayRules.h"
#include "../MedalRules.h"
#include "../ArmyTraits.h"
#include "../NativeAdjacency.h"
#include "../MapPerformance.h"
#include "../ConquestScenarioEvents.h"
#include "../UnitMaintenance.h"
#include "../CardAvailability.h"
#include "../NativeLog.h"
#include <algorithm>
#include <cmath>
#include <set>
#include <queue>

namespace AIStrategy {
namespace {
struct DraftRelief {
    CCountry *country=nullptr;CArmy *army=nullptr;
    int source=-1,target=-1,round=-1;CARD_ID card=INVALID_CARD;
} draftRelief;
int Cost(CCountry *country, CardDef *card, int area) {
    int money = country->GetCardPrice(card), industry = country->GetCardIndustry(card);
    if (IsGameplayConstructionCard(card)) {
        money = GameplayConstructionPrice(country, card, area, false);
        industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        money = GameplayBuildingPrice(card, area, false); industry = GameplayBuildingPrice(card, area, true);
    }
    const int industrialWeight = country->industry < country->money / 2 ? 3 : 2;
    return static_cast<int>(std::max(0LL, std::min(1000000LL, money + industry * static_cast<long long>(industrialWeight))));
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"        (emergency || CampaignBudgetAllows(country, &price, area));
}
void SetCard(ActionNode &action, CardDef *card, int area, int index = 0) {
    action.actionType = ActionNode::CARD_NODE; action.cardId = card->id;
    action.startAreaId = action.targetAreaId = area; action.armyIndex = index; action.x1888 = 0;
}
int DamageWorth(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false, bool immediateAssault = false) {
    if(!card||immediateAssault||!target||target->armyCount!=1||!IsEnemy(country,target)||
       (card->id!=AIR_STRIKE_CARD&&card->id!=BOMBER_CARD)||!GroundAirAvailable(country)||
       !GroundFoughtHere(country,target->id)||GroundAttackAvailable(country,target->id)||
       country->money<4LL*std::max(0,country->GetCardPrice(card))||
       country->industry<4LL*std::max(0,country->GetCardIndustry(card))||
       !Ready(country,card,target->id,-1,false,purchaseReady))return 0;
    CArmy *last=target->GetArmy(0);
    if(!IsLowHealth(last,0.2f))return 0;
    const bool core=target->info.areaType==CAPITAL||target->info.areaType==LARGE_CITY||target->GetIndustryLevel()>=2;
    CardDef *airborne=CObjectDef::Instance()->GetCardDef(AIRBORNE_FORCE_CARD,country);
    const float airportDistance=country->GetMinDstToAirport(target->id);
    const bool airportInRange=airportDistance>0&&airportDistance<country->AirstrikeRadius()&&
        !target->info.sea&&!target->armyDrafting&&!target->armyMovingIn&&!target->armyMovingToFront&&GetAreaUnitCapacity(target->id)>0;
    const bool canOccupy=GroundOccupierAvailable(country,target->id,true)||
        (airborne&&country->CanBuyCard(airborne)&&CanAffordCardWithReserve(country,card,false,airborne)&&
         country->money>=4LL*(std::max(0,country->GetCardPrice(card))+std::max(0,country->GetCardPrice(airborne)))&&
         airportInRange);
    if(!(core&&canOccupy)&&!last->HasCard(COMMANDER)&&!IsHighValue(last))return 0;
    int value = 0;
    if (card->id == NUCLEAR_BOMB_CARD) {
        for (int i = 0; i < target->armyCount; ++i) value += UnitStrategicValue(target->GetArmy(i)) + VictoryAttackValue(target->GetArmy(i));
        value += CapturedThreatRelief(country, target->id);
        value -= static_cast<int>(std::min(2000LL, (std::max(0, target->GetRealTax()) + 2LL * std::max(0, target->GetIndustry())) * 6));
    } else {
        const bool bomber = card->id == BOMBER_CARD;
        ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(bomber ? BOMBER_ARMY : AIRSTRIKE_ARMY, country->name);
        if (!ability) return 0;
        const int extra = GetMedalLevelRule(AIR_FORCE_MEDAL, country->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
"######],
        after: r######"        (emergency || CampaignBudgetAllows(country, &price, area));
}
void SetCard(ActionNode &action, CardDef *card, int area, int index = 0) {
    action.actionType = ActionNode::CARD_NODE; action.cardId = card->id;
    action.startAreaId = action.targetAreaId = area; action.armyIndex = index; action.x1888 = 0;
}
int DamageWorth(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
bool EnemyCanReplaceHeavy(CArea *area) {
    CCountry *enemy=area->country;
    if(!enemy)return false;
    const long long money=enemy->money+std::max(0,enemy->GetTaxes()-GetCountryUnitMaintenanceCost(enemy,false));
    const long long industry=enemy->industry+std::max(0,enemy->GetIndustrys()-GetCountryUnitMaintenanceCost(enemy,true));
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(enemy->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,enemy);
        if(!card||card->type!=ARMY_TYPE_CARD||!enemy->IsCardUnlock(card)||enemy->GetCardRounds(id)>1||
           IsRuntimeCardDisabled(id,enemy->name)||IsConquestScenarioCardUseRestricted(enemy,card)||
           money<enemy->GetCardPrice(card)||industry<enemy->GetCardIndustry(card)||
           !enemy->CountryTroopSummonConditionCheck(card,area->id))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,enemy->name);
        if(GroundUnitRole(ability,enemy)!=2)continue;
        bool resources=true;
        for(const auto &cost:GameplayCardResourceCosts(enemy,card,area->id))
            if(cost.amount>0&&(!cost.enabled||cost.amount>cost.stock))resources=false;
        if(resources)return true;
    }
    return false;
}
bool EliteCanRecover(CArea *source,CArmy *army) {
    if(CombatRecovery(army)>0||GetAreaRestReplenishment(source,army)>0)return true;
    const int budget=NextTurnMovement(army,source);
    if(budget<=0||IsConquestScenarioArmyMovementBlocked(army,source->id))return false;
    PlanningMoveContext movement(source->id,source->GetArmyIdx(army),true);
    using Step=std::pair<int,int>;std::priority_queue<Step,std::vector<Step>,std::greater<Step>> queue;
    std::vector<int> distance(g_Scene.GetNumAreas(),INT_MAX);distance[source->id]=0;queue.emplace(0,source->id);
    while(!queue.empty()) {
        const auto step=queue.top();queue.pop();if(step.first!=distance[step.second])continue;
        for(int id:GetOutgoingAdjacentAreaIDs(&g_Scene,step.second)) {
            const int cost=GetArmyTransitionMovementCost(army,step.second,id);
            if(cost>budget-step.first||distance[id]<=step.first+cost||!movement.CanMoveToAdjacent(step.second,id,cost,true))continue;
            distance[id]=step.first+cost;CArea *area=PlanningArea(id);
            if(distance[id]<budget&&area->country==army->country&&movement.CanStopAt(id)&&GetAreaRestReplenishment(area,army)>0)return true;
            if(movement.CanTransitThrough(id)||area->country==army->country)queue.emplace(distance[id],id);
        }
    }
    return false;
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false, bool immediateAssault = false) {
    if(!card||immediateAssault||!target||target->armyCount!=1||!IsEnemy(country,target)||
       (card->id!=AIR_STRIKE_CARD&&card->id!=BOMBER_CARD)||!GroundAirAvailable(country)||
       !GroundFoughtHere(country,target->id)||GroundAttackAvailable(country,target->id)||
       country->money<4LL*std::max(0,country->GetCardPrice(card))||
       country->industry<4LL*std::max(0,country->GetCardIndustry(card))||
       !Ready(country,card,target->id,-1,false,purchaseReady))return 0;
    CArmy *last=target->GetArmy(0);
    if(!IsLowHealth(last,0.2f))return 0;
    const bool core=target->info.areaType==CAPITAL||target->info.areaType==LARGE_CITY||target->GetIndustryLevel()>=2;
    CardDef *airborne=CObjectDef::Instance()->GetCardDef(AIRBORNE_FORCE_CARD,country);
    const float airportDistance=country->GetMinDstToAirport(target->id);
    const bool airportInRange=airportDistance>0&&airportDistance<country->AirstrikeRadius()&&
        !target->info.sea&&!target->armyDrafting&&!target->armyMovingIn&&!target->armyMovingToFront&&GetAreaUnitCapacity(target->id)>0;
    const bool canOccupy=GroundOccupierAvailable(country,target->id,true)||
        (airborne&&country->CanBuyCard(airborne)&&CanAffordCardWithReserve(country,card,false,airborne)&&
         country->money>=4LL*(std::max(0,country->GetCardPrice(card))+std::max(0,country->GetCardPrice(airborne)))&&
         airportInRange);
    const bool urgentCity=core&&canOccupy&&EnemyCanReplaceHeavy(target);
    const bool escapingElite=(last->HasCard(COMMANDER)||IsHighValue(last))&&EliteCanRecover(target,last);
    if(!urgentCity&&!escapingElite)return 0;
    int value = 0;
    if (card->id == NUCLEAR_BOMB_CARD) {
        for (int i = 0; i < target->armyCount; ++i) value += UnitStrategicValue(target->GetArmy(i)) + VictoryAttackValue(target->GetArmy(i));
        value += CapturedThreatRelief(country, target->id);
        value -= static_cast<int>(std::min(2000LL, (std::max(0, target->GetRealTax()) + 2LL * std::max(0, target->GetIndustry())) * 6));
    } else {
        const bool bomber = card->id == BOMBER_CARD;
        ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(bomber ? BOMBER_ARMY : AIRSTRIKE_ARMY, country->name);
        if (!ability) return 0;
        const int extra = GetMedalLevelRule(AIR_FORCE_MEDAL, country->GetWarMedalLevel(AIR_FORCE_MEDAL)).airAttackBonus;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"int RecruitmentValue(CCountry *country, CArea *area, CardDef *card) {
    ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId, country->name);
    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = std::max(OffensiveRecruitmentNeed(country, area->id), CampaignRecruitmentNeed(country, area->id));
    const bool protection = HasThreatenedRemote(country, area);
    const int need = defense + offense + (protection ? 120 : 0);
    if (need <= 0) return 0;
    const bool support = ability->attackClass == ARMY_ATTACK_ARTILLERY || ability->attackClass == ARMY_ATTACK_ROCKET ||
        ability->targetingMode == ARMY_TARGET_RANGE || ability->UsesCombatRadius();
    double matchup = 1.0; int enemies = 0;
    for (const auto &contact : EnemyContacts(area->id,1)) {
            CArmy *opponent = contact.army;
            if (!opponent || !opponent->basicAbilities) continue;
            matchup += GetArmyMatchupDamageMultiplier(ability, opponent->basicAbilities) /
                std::max(0.1f, GetArmyMatchupDamageMultiplier(opponent->basicAbilities, ability));
            if (!opponent->basicAbilities->CanCounter(ability->attackClass)) matchup += 0.3;
            ++enemies;
    }
    matchup = std::max(0.25, std::min(3.0, matchup / (enemies + 1)));
    const double fire = (ability->minAttack + ability->maxAttack) * 2.5 * ability->attackMultiplier;
    const double power = ability->hp / std::max(0.1f, ability->receivedDamageMultiplier) + fire * 4 * matchup;
"######],
        after: r######"int RecruitmentValue(CCountry *country, CArea *area, CardDef *card) {
    ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId, country->name);
    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = std::max(OffensiveRecruitmentNeed(country, area->id), CampaignRecruitmentNeed(country, area->id));
    const bool protection = HasThreatenedRemote(country, area);
    const int need = defense + offense + (protection ? 120 : 0);
    if (need <= 0) return 0;
    const bool support = ability->attackClass == ARMY_ATTACK_ARTILLERY || ability->attackClass == ARMY_ATTACK_ROCKET ||
        ability->targetingMode == ARMY_TARGET_RANGE || ability->UsesCombatRadius();
    double matchup = 1.0; int enemies = 0;
    for (const auto &contact : EnemyContactView(area->id,1)) {
            CArmy *opponent = contact.army;
            if (!opponent || !opponent->basicAbilities) continue;
            matchup += GetArmyMatchupDamageMultiplier(ability, opponent->basicAbilities) /
                std::max(0.1f, GetArmyMatchupDamageMultiplier(opponent->basicAbilities, ability));
            if (!opponent->basicAbilities->CanCounter(ability->attackClass)) matchup += 0.3;
            ++enemies;
    }
    matchup = std::max(0.25, std::min(3.0, matchup / (enemies + 1)));
    const double fire = (ability->minAttack + ability->maxAttack) * 2.5 * ability->attackMultiplier;
    const double power = ability->hp / std::max(0.1f, ability->receivedDamageMultiplier) + fire * 4 * matchup;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"            if(cost>=distance[next])continue;
            distance[next]=static_cast<int>(cost);queue.emplace(distance[next],next);
        }
    }
    return distance;
}

bool ChooseGroundProduction(CCountry *country,ActionNode &action,bool &saving) {
    const auto &distance=GroundFrontDistances(country);
    CardDef *best=nullptr;int bestArea=-1,bestPriority=-1,bestDistance=INT_MAX,bestValue=INT_MIN;
    bool canSave=false;
    const long long nextMoney=country->money+std::max(0,country->GetTaxes()-GetCountryUnitMaintenanceCost(country,false));
    const long long nextIndustry=country->industry+std::max(0,country->GetIndustrys()-GetCountryUnitMaintenanceCost(country,true));
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||card->type!=ARMY_TYPE_CARD||!country->IsCardUnlock(card)||country->GetCardRounds(id)>0||
           IsConquestScenarioCardUseRestricted(country,card))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(!ability||ability->IsNavy()||ability->IsAirForce()||ability->IsTransport()||ability->movement<=0)continue;
        const bool heavy=ability->id==TANK||ability->id==HEAVY_TANK||ability->attackClass==ARMY_ATTACK_ARTILLERY||
            ability->attackClass==ARMY_ATTACK_ROCKET||ability->retainMovementOnKill;
        for(int areaId:country->areaIdList) {
            CArea *area=g_Scene.GetArea(areaId);
            if(!area||!area->info.enable||area->info.sea||area->country!=country||distance[areaId]==INT_MAX||
               area->armyDrafting||!AreaHasUnitSpace(area)||!country->CountryTroopSummonConditionCheck(card,areaId))continue;
            const int need=std::max(DefenseNeed(country,areaId),std::max(OffensiveRecruitmentNeed(country,areaId),CampaignRecruitmentNeed(country,areaId)));
            const bool emergency=DefenseNeed(country,areaId)>0&&DefenseDeadline(country,areaId)==1;
            if(need<=0&&distance[areaId]>std::max(1,ability->movement)*2)continue;
            if(!country->CanBuyCard(card)||!Ready(country,card,areaId,-1,emergency,true)) {
                if(heavy&&!HasDefenseEmergency(country)&&nextMoney>=country->GetCardPrice(card)&&nextIndustry>=country->GetCardIndustry(card)&&
                   (country->money<country->GetCardPrice(card)||country->industry<country->GetCardIndustry(card)))canSave=true;
                continue;
            }
            const bool lowIndustry=country->industry<std::max(1,country->GetCardIndustry(card));
            const int priority=emergency?3:heavy?2:1;
            if(!heavy&&!emergency&&!lowIndustry&&need<=0)continue;
            const int value=RecruitmentValue(country,area,card);
            if(priority>bestPriority||(priority==bestPriority&&(distance[areaId]<bestDistance||
               (distance[areaId]==bestDistance&&value>bestValue)))) {
                best=card;bestArea=areaId;bestPriority=priority;bestDistance=distance[areaId];bestValue=value;
            }
        }
    }
    auto &memory=longCampaigns[country->id].ground;const int round=g_GameManager.currentTurnNumMinusOne+1;
    saving=canSave&&bestPriority<2&&!HasDefenseEmergency(country)&&memory.savingRound!=round-1;
    if(saving){memory.savingRound=round;return false;}
    if(!best)return false;
    SetCard(action,best,bestArea);return true;
}

int SeaAssaultNeed(CCountry *country,int target,const std::map<int,std::set<CArmy *>> &forces) {
    CArea *objective=PlanningArea(target);
    int enemy=0;
    for(int i=0;i<objective->armyCount;++i)enemy=std::min(10000000,enemy+ArmyPower(objective->GetArmy(i)));
    const int required=std::max(120,enemy*3/2+FutureEnemyPower(country,target)/2);
    std::set<CArmy *> available;
    const auto found=forces.find(target);
    if(found!=forces.end())available=found->second;
"######],
        after: r######"            if(cost>=distance[next])continue;
            distance[next]=static_cast<int>(cost);queue.emplace(distance[next],next);
        }
    }
    return distance;
}

bool ChooseGroundProduction(CCountry *country,ActionNode &action,bool &saving) {
    const auto &distance=GroundFrontDistances(country);
    CardDef *best=nullptr;int bestArea=-1,bestPriority=-1,bestDistance=INT_MAX,bestValue=INT_MIN;
    struct Purchase { CardDef *card;ArmyDef *ability;int area,role,need;bool emergency,ready; };
    std::vector<Purchase> candidates;
    bool canSave=false;int cheapestHeavyIndustry=INT_MAX;
    const bool defenseEmergency=HasDefenseEmergency(country);
    const long long nextMoney=country->money+std::max(0,country->GetTaxes()-GetCountryUnitMaintenanceCost(country,false));
    const long long nextIndustry=country->industry+std::max(0,country->GetIndustrys()-GetCountryUnitMaintenanceCost(country,true));
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||card->type!=ARMY_TYPE_CARD||!country->IsCardUnlock(card)||country->GetCardRounds(id)>0||
           IsConquestScenarioCardUseRestricted(country,card))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(!ability||ability->IsNavy()||ability->IsAirForce()||ability->IsTransport()||ability->movement<=0)continue;
        const int role=GroundUnitRole(ability,country);const bool heavy=role>=2;
        const bool affordable=country->CanBuyCard(card);
        for(int areaId:country->areaIdList) {
            CArea *area=g_Scene.GetArea(areaId);
            if(!area||!area->info.enable||area->info.sea||area->country!=country||distance[areaId]==INT_MAX||
               area->armyDrafting||!AreaHasUnitSpace(area)||!country->CountryTroopSummonConditionCheck(card,areaId))continue;
            const int need=std::max(DefenseNeed(country,areaId),std::max(OffensiveRecruitmentNeed(country,areaId),CampaignRecruitmentNeed(country,areaId)));
            const bool emergency=DefenseNeed(country,areaId)>0&&DefenseDeadline(country,areaId)==1;
            if(need<=0&&distance[areaId]>std::max(1,ability->movement)*2)continue;
            if(heavy)cheapestHeavyIndustry=std::min(cheapestHeavyIndustry,std::max(0,country->GetCardIndustry(card)));
            const bool ready=affordable&&Ready(country,card,areaId,-1,emergency,true);
            if(!ready&&heavy&&!defenseEmergency&&nextMoney>=country->GetCardPrice(card)&&nextIndustry>=country->GetCardIndustry(card)&&
               (country->money<country->GetCardPrice(card)||country->industry<country->GetCardIndustry(card))) {
                bool resources=true;
                for(const auto &cost:GameplayCardResourceCosts(country,card,areaId))
                    if(cost.amount>0&&(!cost.enabled||cost.stock<cost.amount))resources=false;
                canSave|=resources;
            }
            candidates.push_back({card,ability,areaId,role,need,emergency,ready});
        }
    }
    // Compare industry against usable heavy production, not against a light card
    // which has already passed affordability. A MOD without heavies still fills its line.
    const bool lowIndustry=cheapestHeavyIndustry==INT_MAX||country->industry<cheapestHeavyIndustry;
    for(const auto &candidate:candidates) {
        if(!candidate.ready)continue;
        const bool heavy=candidate.role>=2;
        if(!heavy&&!candidate.emergency&&!lowIndustry&&candidate.need<=0)continue;
        const int priority=candidate.emergency?3:heavy?2:1;
        const int value=RecruitmentValue(country,g_Scene.GetArea(candidate.area),candidate.card);
        if(priority>bestPriority||(priority==bestPriority&&(distance[candidate.area]<bestDistance||
           (distance[candidate.area]==bestDistance&&value>bestValue)))) {
            best=candidate.card;bestArea=candidate.area;bestPriority=priority;bestDistance=distance[bestArea];bestValue=value;
        }
    }
    auto &memory=longCampaigns[country->id].ground;const int round=g_GameManager.currentTurnNumMinusOne+1;
    saving=canSave&&bestPriority<2&&!defenseEmergency&&memory.savingRound!=round-1;
    if(saving){memory.savingRound=round;return false;}
    if(!best)return false;
    SetCard(action,best,bestArea);return true;
}

bool GroundInvestmentActive(CCountry *country) {
    const auto &front=GroundFrontDistances(country);
    return std::any_of(front.begin(),front.end(),[](int distance){return distance!=INT_MAX;});
}

int SeaAssaultNeed(CCountry *country,int target,const std::map<int,std::set<CArmy *>> &forces) {
    CArea *objective=PlanningArea(target);
    int enemy=0;
    for(int i=0;i<objective->armyCount;++i)enemy=std::min(10000000,enemy+ArmyPower(objective->GetArmy(i)));
    const int required=std::max(120,enemy*3/2+FutureEnemyPower(country,target)/2);
    std::set<CArmy *> available;
    const auto found=forces.find(target);
    if(found!=forces.end())available=found->second;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"            const int value = UnitStrategicValue(army);
            if (kind < bestKind || (kind == bestKind && value > bestValue)) {
                best = army; bestKind = kind; bestValue = value;
            }
        }
    }
    return best;
}

bool ChooseGarrisonRelief(CCountry *country,ActionNode &action) {
    CardDef *chosen=nullptr;int chosenArea=-1,least=INT_MAX;
    // This detached forecast unit never enters the board or emits lifecycle
    // events. Its unindexed defense simulation cannot enter the persistent cache.
    static CArmy *draft=new CArmy;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->info.sea||area->armyCount!=1||area->country!=country||
           DefenseDeadline(country,id)!=1||area->armyDrafting||!AreaHasUnitSpace(area))continue;
        CArmy *resident=area->GetArmy(0);
        if(!resident||!IsHighValue(resident)||IsLowHealth(resident,0.8f)||!resident->active||resident->movement<=0||
           !GarrisonReserved(resident))continue;
        bool opportunity=false;
        for(int target:PlanningAttackTargets(country,resident,area))
            if(g_Scene.CheckAttackable(id,target,0)){opportunity=true;break;}
        if(!opportunity)for(const auto &move:PlanningReachableMoves(id,0)) {
            CArea *next=g_Scene.GetArea(move.first);
            if(IsCaptureObjective(country,next)){opportunity=true;break;}
            if(resident->movement<=move.second)continue;
            for(int target:PlanningAttackTargets(country,resident,next))
                if(g_Scene.CheckAttackableFrom(id,next->id,target,0)){opportunity=true;break;}
            if(opportunity)break;
        }
        if(!opportunity)continue;
        for(CARD_ID cardId:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
            CardDef *card=CObjectDef::Instance()->GetCardDef(cardId,country);
            if(!card||card->type!=ARMY_TYPE_CARD||!Ready(country,card,id,-1,true))continue;
            ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
            if(!ability||(ability->id!=INFANTRY&&ability->id!=PANZER))continue;
            const int cost=Cost(country,card,id);if(cost>=least)continue;
            draft->basicAbilities=ability;draft->country=country;draft->cards=0;draft->level=0;draft->exp=0;
            draft->morale=MORALE_NORMAL;draft->moraleUpTurn=0;draft->movement=0;draft->active=false;
            draft->maxHp=draft->hp=ability->hp*(100+GetArmyAbility(0)->maxHpPercentage)/100;
            if(AssessDefense(area,{DefenseUnit(draft)},1).fall!=0)continue;
            least=cost;chosen=card;chosenArea=id;
        }
    }
    if(!chosen)return false;
    // Complete production first where a slot exists. The next real board update
    // releases the expensive resident only after its replacement actually lands.
    SetCard(action,chosen,chosenArea);return true;
}

bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &action) {
    if (attack.actionType != ActionNode::ATTACK_NODE) return false;
    CArea *source = g_Scene.GetArea(attack.startAreaId), *target = g_Scene.GetArea(attack.targetAreaId);
    CArmy *army = source ? source->GetArmy(attack.armyIndex) : nullptr;
    CArmy *defender = target ? target->GetArmy(0) : nullptr;
    if (!army || !defender || army->IsTransport()) return false;
    const auto before = ForecastCombat(source, source, army, target, defender, army->hp, defender->hp);
    int best = 40;
    CardDef *commander = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, country);
    if (army == PreferredCommanderArmy(country)) {
        const auto current = GetArmyAbility(army->level);
        const auto officer = GetCommanderAbility(country->GetCommanderLevel());
"######],
        after: r######"            const int value = UnitStrategicValue(army);
            if (kind < bestKind || (kind == bestKind && value > bestValue)) {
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
        if(!resident||!IsHighValue(resident)||IsLowHealth(resident,0.8f)||!resident->active||resident->movement<=0||
           !GarrisonReserved(resident))continue;
        bool opportunity=false;
        for(int target:PlanningAttackTargets(country,resident,area))
            if(g_Scene.CheckAttackable(id,target,0)){opportunity=true;break;}
        if(!opportunity)for(const auto &move:PlanningReachableMoves(id,0)) {
            CArea *next=g_Scene.GetArea(move.first);
            if(IsCaptureObjective(country,next)){opportunity=true;break;}
            if(resident->movement<=move.second)continue;
            for(int target:PlanningAttackTargets(country,resident,next))
                if(g_Scene.CheckAttackableFrom(id,next->id,target,0)){opportunity=true;break;}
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
            CardDef *card=CObjectDef::Instance()->GetCardDef(cardId,country);
            if(!card||card->type!=ARMY_TYPE_CARD||!country->CanBuyCard(card)||
               !CanRecruitGroundArmyReplacing(country,card,area,departure>=0?resident:nullptr)||
               !CanAffordCardWithReserve(country,card,true))continue;
            ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
            const int role=GroundUnitRole(ability,country);
            if(role<1||role>2||!ability->canOccupy)continue;
            const int cost=Cost(country,card,id);if(cost>=least)continue;
            draft->basicAbilities=ability;draft->country=country;draft->cards=0;draft->level=0;draft->exp=0;
            draft->morale=MORALE_NORMAL;draft->moraleUpTurn=0;draft->movement=0;draft->active=false;
            draft->maxHp=draft->hp=ability->hp*(100+GetArmyAbility(0)->maxHpPercentage)/100;
            // Armored cars and inexpensive MOD armor can be the cheapest safe
            // replacement even when their stats classify them as assault units.
            if(UnitStrategicValue(draft)>=UnitStrategicValue(resident))continue;
            if(AssessDefense(area,{DefenseUnit(draft)},1).fall!=0)continue;
            least=cost;chosen=card;chosenArea=id;chosenTarget=departure;chosenResident=resident;
        }
    }
    if(!chosen)return false;
    if(chosenTarget>=0) {
        draftRelief.country=country;draftRelief.army=chosenResident;draftRelief.source=chosenArea;
        draftRelief.target=chosenTarget;draftRelief.card=chosen->id;draftRelief.round=g_GameManager.currentTurnNumMinusOne;
        action={};action.cardId=INVALID_CARD;action.actionType=ActionNode::MOVE_NODE;
        action.startAreaId=chosenArea;action.targetAreaId=chosenTarget;action.armyIndex=0;
        return true;
    }
    // Complete production first where a slot exists. The next real board update
    // releases the expensive resident only after its replacement actually lands.
    SetCard(action,chosen,chosenArea);return true;
}

void ResetGarrisonDeparture() { draftRelief={}; }
bool ValidateGarrisonDeparture(CArea *source,CArea *target,CArmy *army) {
    if(draftRelief.army!=army||draftRelief.source!=source->id)return true;
    CardDef *card=CObjectDef::Instance()->GetCardDef(draftRelief.card,source->country);
    const auto path=g_Scene.GetMovePathAreaIds(source->id,target->id,source->GetArmyIdx(army));
    const bool valid=path.size()>1&&std::all_of(path.begin(),path.end(),[&](int id){return g_Scene.GetArea(id)->country==source->country;})&&
        draftRelief.target==target->id&&draftRelief.country==source->country&&
        target->country==source->country&&draftRelief.round==g_GameManager.currentTurnNumMinusOne&&
        source->country->CanBuyCard(card)&&CanRecruitGroundArmyReplacing(source->country,card,source,army)&&
        CanAffordCardWithReserve(source->country,card,true);
    if(!valid)draftRelief={};
    return valid;
}
bool CompleteGarrisonDeparture(CArea *source,CArea *target,CArmy *army) {
    if(draftRelief.army!=army||draftRelief.source!=source->id||draftRelief.target!=target->id)return true;
    const auto plan=draftRelief;draftRelief={};
    CardDef *card=CObjectDef::Instance()->GetCardDef(plan.card,plan.country);
    // Called synchronously after removal, before occupation/encirclement events.
    // Ordinary purchase validation, medal upgrades and resource charging remain authoritative.
    if(plan.country->CanBuyCard(card)&&plan.country->CheckCardTargetArea(card,source->id))
        plan.country->UseCard(card,source->id,0);
    if(!source->armyDrafting) {
        source->AddArmy(army,false);
        WriteNativeLog("AI","garrison replacement rejected source=%d; resident retained",source->id);
        return false;
    }
    WriteNativeLog("AI","garrison replacement committed source=%d target=%d card=%d",source->id,target->id,static_cast<int>(plan.card));
    return true;
}

bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &action) {
    if (attack.actionType != ActionNode::ATTACK_NODE) return false;
    // All paid preparation shares the ground budget. Otherwise this earlier
    // entry spends the money which the later economic planner intended to save.
    if(GroundInvestmentActive(country))return false;
    CArea *source = g_Scene.GetArea(attack.startAreaId), *target = g_Scene.GetArea(attack.targetAreaId);
    CArmy *army = source ? source->GetArmy(attack.armyIndex) : nullptr;
    CArmy *defender = target ? target->GetArmy(0) : nullptr;
    if (!army || !defender || army->IsTransport()) return false;
    const auto before = ForecastCombat(source, source, army, target, defender, army->hp, defender->hp);
    int best = 40;
    CardDef *commander = CObjectDef::Instance()->GetCardDef(COMMANDER_CARD, country);
    if (army == PreferredCommanderArmy(country)) {
        const auto current = GetArmyAbility(army->level);
        const auto officer = GetCommanderAbility(country->GetCommanderLevel());
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"        if (value > best) { best = value; SetCard(action, supply, source->id); }
    }
    return best > 40;
}

bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    MAP_TIMING_SCOPE("ai-cards");
    bool saving=false;
    if(ChooseGroundProduction(country,action,saving))return true;
    if(saving)return false;
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
    std::vector<int> candidateAreas;
    bool areasReady=false;
    int best = 20;
    for (CARD_ID id : ids) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (!card || !country->CanBuyCard(card)) continue;
        if (campaignOnly && card->type != ARMY_TYPE_CARD && card->type != NAVY_TYPE_CARD) continue;
        if (id == RESEARCH_CARD && card->type == STRATEGY_TYPE_CARD) {
            if (!HasDefenseEmergency(country) && CanAffordCardWithReserve(country, card, false)) {
                const int value = CampaignBudgetAllows(country, card, -1) ?
                    500 / std::max(1, country->tech) - Cost(country, card, -1) / 3 + CampaignCardValue(country, nullptr, card) : 0;
                if (value > best) { best = value; SetCard(action, card, -1); }
            }
            continue;
        }
        if (card->type == AIR_FORCE_TYPE_CARD && (id == AIR_STRIKE_CARD || id == BOMBER_CARD || id == NUCLEAR_BOMB_CARD)) {
"######],
        after: r######"        if (value > best) { best = value; SetCard(action, supply, source->id); }
    }
    return best > 40;
}

bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    MAP_TIMING_SCOPE("ai-cards");
    bool saving=false;
    if(ChooseGroundProduction(country,action,saving))return true;
    if(saving)return false;
    const bool groundInvestment=GroundInvestmentActive(country);
    const auto ids = CObjectDef::Instance()->GetCardIdsForCountry(country->name);
    std::vector<int> candidateAreas;
    bool areasReady=false;
    int best = 20;
    for (CARD_ID id : ids) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (!card || !country->CanBuyCard(card)) continue;
        if(groundInvestment&&id!=AIR_STRIKE_CARD&&id!=BOMBER_CARD&&id!=AIRBORNE_FORCE_CARD)continue;
        if (campaignOnly && card->type != ARMY_TYPE_CARD && card->type != NAVY_TYPE_CARD) continue;
        if (id == RESEARCH_CARD && card->type == STRATEGY_TYPE_CARD) {
            if (!HasDefenseEmergency(country) && CanAffordCardWithReserve(country, card, false)) {
                const int value = CampaignBudgetAllows(country, card, -1) ?
                    500 / std::max(1, country->tech) - Cost(country, card, -1) / 3 + CampaignCardValue(country, nullptr, card) : 0;
                if (value > best) { best = value; SetCard(action, card, -1); }
            }
            continue;
        }
        if (card->type == AIR_FORCE_TYPE_CARD && (id == AIR_STRIKE_CARD || id == BOMBER_CARD || id == NUCLEAR_BOMB_CARD)) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"                    value += UnitStrategicValue(army) * std::max(0, army->GetMaxStrength() - army->hp) / std::max(1, army->GetMaxStrength());
                }
                value = value * 3 - Cost(country, card, areaId);
            } else if (id == ACE_FORCES_CARD && area->armyCount > 0 && UnitBattleOpportunity(area->GetArmy(0)) > 0)
                value = UnitStrategicValue(area->GetArmy(0)) / 2 - Cost(country, card, areaId);
            value += CampaignCardValue(country, area, card);
            if(campaignOnly&&DefenseNeed(country,areaId)>0&&area->armyCount==0)value+=1200+DefensePriority(country,areaId);
            if (value > best) { best = value; SetCard(action, card, areaId); }
        }
    }
    ChooseSeaAssaultPurchase(country,action,best);
    return best > 20;
}
}
"######],
        after: r######"                    value += UnitStrategicValue(army) * std::max(0, army->GetMaxStrength() - army->hp) / std::max(1, army->GetMaxStrength());
                }
                value = value * 3 - Cost(country, card, areaId);
            } else if (id == ACE_FORCES_CARD && area->armyCount > 0 && UnitBattleOpportunity(area->GetArmy(0)) > 0)
                value = UnitStrategicValue(area->GetArmy(0)) / 2 - Cost(country, card, areaId);
            value += CampaignCardValue(country, area, card);
            if(campaignOnly&&DefenseNeed(country,areaId)>0&&area->armyCount==0)value+=1200+DefensePriority(country,areaId);
            if (value > best) { best = value; SetCard(action, card, areaId); }
        }
    }
    if(!groundInvestment)ChooseSeaAssaultPurchase(country,action,best);
    return best > 20;
}
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.h",
        before: &[r######"#pragma once
struct CCountry;
struct CArmy;
struct ActionNode;
namespace AIStrategy {
CArmy *PreferredCommanderArmy(CCountry *country);
bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly = false);
bool ChooseGarrisonRelief(CCountry *country,ActionNode &action);
}
"######],
        after: r######"#pragma once
struct CCountry;
struct CArmy;
struct ActionNode;
struct CArea;
namespace AIStrategy {
CArmy *PreferredCommanderArmy(CCountry *country);
bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly = false);
bool ChooseGarrisonRelief(CCountry *country,ActionNode &action);
void ResetGarrisonDeparture();
bool ValidateGarrisonDeparture(CArea *source,CArea *target,CArmy *army);
bool CompleteGarrisonDeparture(CArea *source,CArea *target,CArmy *army);
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICombatOdds.cpp",
        before: &[r######"#include "AICombatOdds.h"
#include <algorithm>
#include <cmath>
#include <map>
#include <tuple>
#include <vector>

namespace AIStrategy {
namespace {
struct Distribution { std::vector<double> cumulative; int low = 0, high = 0; unsigned long long used = 0; };
std::map<std::pair<int, int>, Distribution> distributions;
unsigned long long clock = 0;
const Distribution &DiceDistribution(int span, int dice) {
"######],
        after: r######"#include "AICombatOdds.h"
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <map>
#include <tuple>
#include <vector>

namespace AIStrategy {
namespace {
struct Distribution { std::vector<double> cumulative; int low = 0, high = 0; unsigned long long used = 0; };
std::map<std::pair<int, int>, Distribution> distributions;
unsigned long long clock = 0;
const Distribution &DiceDistribution(int span, int dice) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICombatOdds.cpp",
        before: &[r######"    Distribution result; result.used = ++clock;
    double sum = 0;
    for (double p : probability) { sum += p; result.cumulative.push_back(std::min(1.0, sum)); }
    result.cumulative.back() = 1.0;
    result.low = std::upper_bound(result.cumulative.begin(), result.cumulative.end(), 0.10) - result.cumulative.begin();
    result.high = std::lower_bound(result.cumulative.begin(), result.cumulative.end(), 0.90) - result.cumulative.begin();
    return distributions.emplace(key, std::move(result)).first->second;
}
}

DamageOdds PredictDiceDamage(int minimum, int maximum, int dice, int extra,
                            int defense, int targetDice, float multiplier, int targetHp,
                            bool minimumOne, float postMultiplier) {
    minimum = std::max(0, minimum); maximum = std::max(minimum, maximum);
    dice = std::max(1, std::min(5, dice));
    const long long base = static_cast<long long>(minimum) * dice;
    const long long top = static_cast<long long>(maximum) * dice;
    const long long adjustment = static_cast<long long>(extra) * dice - static_cast<long long>(defense) * targetDice;
    auto damage = [&](double roll) {
        const float scaled = static_cast<float>(roll + adjustment) * multiplier;
        const int primary = static_cast<int>(std::max(minimumOne ? 1.0 : 0.0, std::min(2147483647.0, static_cast<double>(scaled))));
"######],
        after: r######"    Distribution result; result.used = ++clock;
    double sum = 0;
    for (double p : probability) { sum += p; result.cumulative.push_back(std::min(1.0, sum)); }
    result.cumulative.back() = 1.0;
    result.low = std::upper_bound(result.cumulative.begin(), result.cumulative.end(), 0.10) - result.cumulative.begin();
    result.high = std::lower_bound(result.cumulative.begin(), result.cumulative.end(), 0.90) - result.cumulative.begin();
    return distributions.emplace(key, std::move(result)).first->second;
}
}

static DamageOdds ComputeDiceDamage(int minimum, int maximum, int dice, int extra,
                            int defense, int targetDice, float multiplier, int targetHp,
                            bool minimumOne, float postMultiplier) {
    minimum = std::max(0, minimum); maximum = std::max(minimum, maximum);
    dice = std::max(1, std::min(5, dice));
    const long long base = static_cast<long long>(minimum) * dice;
    const long long top = static_cast<long long>(maximum) * dice;
    const long long adjustment = static_cast<long long>(extra) * dice - static_cast<long long>(defense) * targetDice;
    auto damage = [&](double roll) {
        const float scaled = static_cast<float>(roll + adjustment) * multiplier;
        const int primary = static_cast<int>(std::max(minimumOne ? 1.0 : 0.0, std::min(2147483647.0, static_cast<double>(scaled))));
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICombatOdds.cpp",
        before: &[r######"        else {
            long long left = base, right = top;
            while (left < right) { const long long mid = left + (right - left) / 2; if (damage(mid) >= targetHp) right = mid; else left = mid + 1; }
            const double delta = mean - left;
            result.lethalLower = delta > 0 ? delta * delta / (variance + delta * delta) : 0;
            result.lethalUpper = delta < 0 ? variance / (variance + delta * delta) : 1;
        }
    }
    return result;
}
}
"######],
        after: r######"        else {
            long long left = base, right = top;
            while (left < right) { const long long mid = left + (right - left) / 2; if (damage(mid) >= targetHp) right = mid; else left = mid + 1; }
            const double delta = mean - left;
            result.lethalLower = delta > 0 ? delta * delta / (variance + delta * delta) : 0;
            result.lethalUpper = delta < 0 ? variance / (variance + delta * delta) : 1;
        }
    }
    return result;
}

DamageOdds PredictDiceDamage(int minimum,int maximum,int dice,int extra,
                            int defense,int targetDice,float multiplier,int targetHp,
                            bool minimumOne,float postMultiplier) {
    // The distribution is a pure function of these numeric inputs. Different
    // armies and hypothetical volleys can therefore share the exact result.
    struct Entry {
        std::array<std::uint32_t,10> key{};
        DamageOdds value{};
        bool ready=false;
    };
    static thread_local std::array<Entry,8192> cache;
    std::array<std::uint32_t,10> key{{static_cast<std::uint32_t>(minimum),static_cast<std::uint32_t>(maximum),
        static_cast<std::uint32_t>(dice),static_cast<std::uint32_t>(extra),static_cast<std::uint32_t>(defense),
        static_cast<std::uint32_t>(targetDice),static_cast<std::uint32_t>(targetHp),minimumOne?1u:0u,0,0}};
    static_assert(sizeof(multiplier)==sizeof(key[8]),"Damage multiplier key width");
    std::memcpy(&key[8],&multiplier,sizeof(multiplier));
    std::memcpy(&key[9],&postMultiplier,sizeof(postMultiplier));
    std::uint32_t hash=2166136261u;
    for(auto part:key){hash^=part;hash*=16777619u;}
    hash^=hash>>16;
    auto &entry=cache[hash&(cache.size()-1)];
    if(entry.ready&&entry.key==key)return entry.value;
    const auto result=ComputeDiceDamage(minimum,maximum,dice,extra,defense,targetDice,multiplier,targetHp,minimumOne,postMultiplier);
    entry.key=key;entry.value=result;entry.ready=true;
    return result;
}
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGroundDoctrine.cpp",
        before: &[r######"}

void CaptureGroundOrigins() {
    for(CCountry *country:g_GameManager.allCountry) {
        auto &memory=longCampaigns[country->id].ground;memory.homeland.clear();
        for(int id:country->areaIdList) {
            CArea *area=g_Scene.GetArea(id);if(area&&area->country==country&&area->info.enable)
                memory.homeland.emplace(id,HomelandValue(area));
        }
        memory.originsKnown=true;
    }
}
void ObserveGroundEconomy() {
    RecoverScenarioOrigins();
    for(CCountry *country:g_GameManager.allCountry) {
        auto &m=longCampaigns[country->id].ground;
        if(m.sampledRound==Round())continue;
        const double x=Round(),money=country->GetTaxes(),industry=country->GetIndustrys();
        // Online covariance retains the complete time series' regression slope
        // with constant storage and constant update cost, including income falls.
        const double dx=x-m.meanRound,dm=money-m.meanMoney,di=industry-m.meanIndustry;
        ++m.samples;m.meanRound+=dx/m.samples;m.meanMoney+=dm/m.samples;m.meanIndustry+=di/m.samples;
        m.roundVariance+=dx*(x-m.meanRound);
        m.moneyCovariance+=dx*(money-m.meanMoney);m.industryCovariance+=dx*(industry-m.meanIndustry);
        m.sampledRound=Round();
    }
}
void RefreshGroundPriorities(CCountry *country) {
"######],
        after: r######"}

void CaptureGroundOrigins() {
    for(CCountry *country:g_GameManager.allCountry) {
        auto &memory=longCampaigns[country->id].ground;memory.homeland.clear();
        for(int id:country->areaIdList) {
            CArea *area=g_Scene.GetArea(id);if(area&&area->country==country&&area->info.enable)
                memory.homeland.emplace(id,HomelandValue(area));
        }
        memory.originsKnown=true;
        memory.acquisitionsKnown=true;memory.acquired.clear();
    }
}
void ObserveGroundEconomy() {
    RecoverScenarioOrigins();
    for(CCountry *country:g_GameManager.allCountry) {
        auto &m=longCampaigns[country->id].ground;
        if(m.sampledRound==Round())continue;
        const double x=Round(),money=country->GetTaxes(),industry=country->GetIndustrys();
        if(m.trendRound>=0&&Round()>m.trendRound) {
            const double growth=(money-m.lastMoney+2*(industry-m.lastIndustry))/(Round()-m.trendRound);
            m.recentGrowth=m.trendRound==Round()-1?m.recentGrowth*0.5+growth*0.5:growth;
        }
        m.lastMoney=money;m.lastIndustry=industry;m.trendRound=Round();
        for(auto it=m.acquired.begin();it!=m.acquired.end();) {
            CArea *area=g_Scene.GetArea(it->first);
            if(!area||!area->info.enable||area->country!=country)it=m.acquired.erase(it);else ++it;
        }
        for(int id:country->areaIdList)if(!m.homeland.count(id)&&!m.acquired.count(id))
            m.acquired.emplace(id,m.acquisitionsKnown?Round():-1);
        m.acquisitionsKnown=true;
        // Online covariance retains the complete time series' regression slope
        // with constant storage and constant update cost, including income falls.
        const double dx=x-m.meanRound,dm=money-m.meanMoney,di=industry-m.meanIndustry;
        ++m.samples;m.meanRound+=dx/m.samples;m.meanMoney+=dm/m.samples;m.meanIndustry+=di/m.samples;
        m.roundVariance+=dx*(x-m.meanRound);
        m.moneyCovariance+=dx*(money-m.meanMoney);m.industryCovariance+=dx*(industry-m.meanIndustry);
        m.sampledRound=Round();
    }
}
void RefreshGroundPriorities(CCountry *country) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGroundDoctrine.cpp",
        before: &[r######"            greatest=lost[enemy];priorityEnemy=enemy;enemyPriority=2;
        }
    } else {
        std::set<CCountry *> neighbors;
        for(int id:country->areaIdList)for(int next:GetOutgoingAdjacentAreaIDs(&g_Scene,id)) {
            CArea *area=g_Scene.GetArea(next);if(area&&IsEnemy(country,area))neighbors.insert(area->country);
        }
        double fastest=0;
        for(CCountry *enemy:g_GameManager.allCountry)if(neighbors.count(enemy)) {
            const auto &growth=longCampaigns[enemy->id].ground;
            const double slope=growth.roundVariance>0?(growth.moneyCovariance+2*growth.industryCovariance)/growth.roundVariance:0;
            if(slope>fastest){fastest=slope;priorityEnemy=enemy;enemyPriority=1;}
        }
    }
    if(priorityEnemy)for(int id:priorityEnemy->areaIdList) {
        CArea *area=g_Scene.GetArea(id);if(!area||!area->info.enable||area->country!=priorityEnemy)continue;
        const bool newlyTaken=!longCampaigns[priorityEnemy->id].ground.homeland.count(id);
        priorities[id]+=enemyPriority==2?800:400+(newlyTaken?800:0)+
            static_cast<int>(std::min(1200LL,std::max(0,area->GetRealTax())*3LL+std::max(0,area->GetIndustry())*6LL));
    }
}
int GroundAreaPriority(CCountry *country,CArea *area) {
    return country==priorityOwner&&area&&area->id>=0&&area->id<static_cast<int>(priorities.size())?priorities[area->id]:0;
}
int GroundEnemyPriority(CCountry *enemy) { return enemy&&enemy==priorityEnemy?enemyPriority:0; }
void GroundActionSettled(CCountry *country,const CountryAction &action,bool progressed) {
    if(!country||!progressed)return;
"######],
        after: r######"            greatest=lost[enemy];priorityEnemy=enemy;enemyPriority=2;
        }
    } else {
        std::set<CCountry *> neighbors;
        for(int id:country->areaIdList)for(int next:GetOutgoingAdjacentAreaIDs(&g_Scene,id)) {
            CArea *area=g_Scene.GetArea(next);if(area&&IsEnemy(country,area))neighbors.insert(area->country);
        }
        double fastest=0;
        for(CCountry *enemy:g_GameManager.allCountry)if(neighbors.count(enemy)) {
            const auto &growth=longCampaigns[enemy->id].ground;
            const double lifetime=growth.roundVariance>0?(growth.moneyCovariance+2*growth.industryCovariance)/growth.roundVariance:0;
            const double slope=std::max(lifetime,growth.recentGrowth);
            if(slope>fastest){fastest=slope;priorityEnemy=enemy;enemyPriority=1;}
        }
    }
    if(priorityEnemy)for(int id:priorityEnemy->areaIdList) {
        CArea *area=g_Scene.GetArea(id);if(!area||!area->info.enable||area->country!=priorityEnemy)continue;
        const auto &acquired=longCampaigns[priorityEnemy->id].ground.acquired;
        const auto conquest=acquired.find(id);
        const bool newlyTaken=conquest!=acquired.end()&&conquest->second>=0&&Round()-conquest->second<=2;
        priorities[id]+=enemyPriority==2?800:400+(newlyTaken?800:0)+
            static_cast<int>(std::min(1200LL,std::max(0,area->GetRealTax())*3LL+std::max(0,area->GetIndustry())*6LL));
    }
}
int GroundAreaPriority(CCountry *country,CArea *area) {
    return country==priorityOwner&&area&&area->id>=0&&area->id<static_cast<int>(priorities.size())?priorities[area->id]:0;
}
int GroundEnemyPriority(CCountry *enemy) { return enemy&&enemy==priorityEnemy?enemyPriority:0; }
void GroundActionSettled(CCountry *country,const CountryAction &action,bool progressed) {
    if(!country||!progressed)return;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGroundDoctrine.cpp",
        before: &[r######"}
bool GroundAirAvailable(CCountry *country) { return longCampaigns[country->id].ground.airStrikeRound!=Round(); }

void WriteGroundMemory(TiXmlElement *country,const GroundMemory &m) {
    auto e=country->FirstChildElement("groundDoctrine");
    if(!e){e=new TiXmlElement("groundDoctrine");country->LinkEndChild(e);}
    e->SetAttribute("version",1);e->SetAttribute("originsKnown",m.originsKnown?1:0);
    e->SetAttribute("sampledRound",m.sampledRound);e->SetAttribute("samples",m.samples);
    e->SetAttribute("actionRound",m.actionRound);e->SetAttribute("airStrikeRound",m.airStrikeRound);
    e->SetAttribute("savingRound",m.savingRound);
#define VALUE(name) e->SetDoubleAttribute(#name,m.name)
    VALUE(meanRound);VALUE(meanMoney);VALUE(meanIndustry);VALUE(roundVariance);VALUE(moneyCovariance);VALUE(industryCovariance);
#undef VALUE
    while(auto child=e->FirstChildElement("home"))e->RemoveChild(child);
    while(auto child=e->FirstChildElement("groundTarget"))e->RemoveChild(child);
    for(const auto &home:m.homeland){auto child=new TiXmlElement("home");child->SetAttribute("area",home.first);child->SetAttribute("value",home.second);e->LinkEndChild(child);}
    for(int area:m.groundTargets){auto child=new TiXmlElement("groundTarget");child->SetAttribute("area",area);e->LinkEndChild(child);}
}
bool ReadGroundMemory(TiXmlElement *country,GroundMemory &m,const std::set<int> &areas,int round) {
    auto e=country->FirstChildElement("groundDoctrine");if(!e)return true;
    int version=0,known=0;
    if(e->NextSiblingElement("groundDoctrine")||!Integer(e,"version",version,1,1)||!Integer(e,"originsKnown",known,0,1)||
       !Integer(e,"sampledRound",m.sampledRound,-1,round)||!Integer(e,"samples",m.samples,0,round)||
       !Integer(e,"actionRound",m.actionRound,-1,round)||!Integer(e,"airStrikeRound",m.airStrikeRound,-1,round)||
       !Integer(e,"savingRound",m.savingRound,-1,round))return false;
    m.originsKnown=known!=0;
#define VALUE(name) if(e->QueryDoubleAttribute(#name,&m.name)!=TIXML_SUCCESS||!std::isfinite(m.name))return false
    VALUE(meanRound);VALUE(meanMoney);VALUE(meanIndustry);VALUE(roundVariance);VALUE(moneyCovariance);VALUE(industryCovariance);
#undef VALUE
    if(m.meanRound<0||m.meanRound>round||m.roundVariance<0||(m.samples==0)!=(m.sampledRound<0))return false;
    for(auto child=e->FirstChildElement("home");child;child=child->NextSiblingElement("home")) {
        int id,value;if(!Integer(child,"area",id,0,32766)||!areas.count(id)||!Integer(child,"value",value,0,6000)||!m.homeland.emplace(id,value).second)return false;
    }
    for(auto child=e->FirstChildElement("groundTarget");child;child=child->NextSiblingElement("groundTarget")) {
        int id;if(!Integer(child,"area",id,0,32766)||!areas.count(id)||!m.groundTargets.insert(id).second)return false;
    }
"######],
        after: r######"}
bool GroundAirAvailable(CCountry *country) { return longCampaigns[country->id].ground.airStrikeRound!=Round(); }

void WriteGroundMemory(TiXmlElement *country,const GroundMemory &m) {
    auto e=country->FirstChildElement("groundDoctrine");
    if(!e){e=new TiXmlElement("groundDoctrine");country->LinkEndChild(e);}
    e->SetAttribute("version",1);e->SetAttribute("originsKnown",m.originsKnown?1:0);
    e->SetAttribute("sampledRound",m.sampledRound);e->SetAttribute("samples",m.samples);
    e->SetAttribute("actionRound",m.actionRound);e->SetAttribute("airStrikeRound",m.airStrikeRound);
    e->SetAttribute("savingRound",m.savingRound);
    e->SetAttribute("acquisitionsKnown",m.acquisitionsKnown?1:0);e->SetAttribute("trendRound",m.trendRound);
    e->SetDoubleAttribute("lastMoney",m.lastMoney);e->SetDoubleAttribute("lastIndustry",m.lastIndustry);
    e->SetDoubleAttribute("recentGrowth",m.recentGrowth);
#define VALUE(name) e->SetDoubleAttribute(#name,m.name)
    VALUE(meanRound);VALUE(meanMoney);VALUE(meanIndustry);VALUE(roundVariance);VALUE(moneyCovariance);VALUE(industryCovariance);
#undef VALUE
    while(auto child=e->FirstChildElement("home"))e->RemoveChild(child);
    while(auto child=e->FirstChildElement("groundTarget"))e->RemoveChild(child);
    while(auto child=e->FirstChildElement("acquired"))e->RemoveChild(child);
    for(const auto &home:m.homeland){auto child=new TiXmlElement("home");child->SetAttribute("area",home.first);child->SetAttribute("value",home.second);e->LinkEndChild(child);}
    for(int area:m.groundTargets){auto child=new TiXmlElement("groundTarget");child->SetAttribute("area",area);e->LinkEndChild(child);}
    for(const auto &entry:m.acquired){auto child=new TiXmlElement("acquired");child->SetAttribute("area",entry.first);child->SetAttribute("round",entry.second);e->LinkEndChild(child);}
}
bool ReadGroundMemory(TiXmlElement *country,GroundMemory &m,const std::set<int> &areas,int round) {
    auto e=country->FirstChildElement("groundDoctrine");if(!e)return true;
    int version=0,known=0;
    if(e->NextSiblingElement("groundDoctrine")||!Integer(e,"version",version,1,1)||!Integer(e,"originsKnown",known,0,1)||
       !Integer(e,"sampledRound",m.sampledRound,-1,round)||!Integer(e,"samples",m.samples,0,round)||
       !Integer(e,"actionRound",m.actionRound,-1,round)||!Integer(e,"airStrikeRound",m.airStrikeRound,-1,round)||
       !Integer(e,"savingRound",m.savingRound,-1,round))return false;
    m.originsKnown=known!=0;
    if(e->Attribute("trendRound")||e->Attribute("acquisitionsKnown")||e->Attribute("lastMoney")||
       e->Attribute("lastIndustry")||e->Attribute("recentGrowth")||e->FirstChildElement("acquired")) {
        int tracked=0;
        if(!Integer(e,"trendRound",m.trendRound,-1,round)||!Integer(e,"acquisitionsKnown",tracked,0,1)||
           e->QueryDoubleAttribute("lastMoney",&m.lastMoney)!=TIXML_SUCCESS||!std::isfinite(m.lastMoney)||
           e->QueryDoubleAttribute("lastIndustry",&m.lastIndustry)!=TIXML_SUCCESS||!std::isfinite(m.lastIndustry)||
           e->QueryDoubleAttribute("recentGrowth",&m.recentGrowth)!=TIXML_SUCCESS||!std::isfinite(m.recentGrowth))return false;
        m.acquisitionsKnown=tracked!=0;
        for(auto child=e->FirstChildElement("acquired");child;child=child->NextSiblingElement("acquired")) {
            int id,when;
            if(!Integer(child,"area",id,0,32766)||!areas.count(id)||!Integer(child,"round",when,-1,round)||
               !m.acquired.emplace(id,when).second)return false;
        }
    }
#define VALUE(name) if(e->QueryDoubleAttribute(#name,&m.name)!=TIXML_SUCCESS||!std::isfinite(m.name))return false
    VALUE(meanRound);VALUE(meanMoney);VALUE(meanIndustry);VALUE(roundVariance);VALUE(moneyCovariance);VALUE(industryCovariance);
#undef VALUE
    if(m.meanRound<0||m.meanRound>round||m.roundVariance<0||(m.samples==0)!=(m.sampledRound<0))return false;
    for(auto child=e->FirstChildElement("home");child;child=child->NextSiblingElement("home")) {
        int id,value;if(!Integer(child,"area",id,0,32766)||!areas.count(id)||!Integer(child,"value",value,0,6000)||!m.homeland.emplace(id,value).second)return false;
    }
    for(auto child=e->FirstChildElement("groundTarget");child;child=child->NextSiblingElement("groundTarget")) {
        int id;if(!Integer(child,"area",id,0,32766)||!areas.count(id)||!m.groundTargets.insert(id).second)return false;
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"            static_cast<int>(UnitStrategicValue(result.units[0].army) *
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
        return (NeedsRecovery(unit.army)&&!counterattack)||
            (allocated.count(unit.army)&&!counterattack)||(!counterattack&&!allowed&&!CampaignAllows(unit.army,target->id));
    }), candidates.end());
    if (candidates.empty()) return result;
    std::unordered_map<CArmy *, int> fireOrder;
    for (const auto &unit : candidates) {
        const auto hit = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, target->GetArmy(0), unit.army->hp, target->GetArmy(0)->hp);
        fireOrder[unit.army] = AttackInitiative(unit.army,hit);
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
"######],
        after: r######"            static_cast<int>(UnitStrategicValue(result.units[0].army) *
                static_cast<long long>(exposed) / std::max(1, required))) / result.turns);
    }
    return result;
}

Operation Evaluate(CArea *target, std::vector<Participant> candidates, const AllocatedArmies &allocated) {
    MAP_TIMING_SCOPE("ai-coalition");
    Operation result; result.target = target->id;
    const bool allowed=CampaignAllowsAllAt(target->id);
    const bool isolated=IsIsolatedGroundTarget(planningCountry,target);
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](const Participant &unit) {
        const auto guard=garrisons.find(unit.army);
        bool counterattack=false;
        if(guard!=garrisons.end()&&guard->second.target==unit.source->id) {
            for(int round=0;round<DefenseDeadline(planningCountry,unit.source->id);++round)
                for(const auto &contact:EnemyContactView(unit.source->id,round))counterattack|=contact.source==target;
        }
        return (isolated&&(unit.round!=0||(unit.position!=unit.source->id&&!g_Scene.CheckAdjacent(unit.source->id,target->id))))||
            (NeedsRecovery(unit.army)&&!counterattack)||
            (allocated.count(unit.army)&&!counterattack)||(!counterattack&&!allowed&&!CampaignAllows(unit.army,target->id));
    }), candidates.end());
    if (candidates.empty()) return result;
    std::unordered_map<CArmy *, int> fireOrder;
    for (const auto &unit : candidates) {
        const auto hit = ForecastCombat(unit.source, g_Scene.GetArea(unit.position), unit.army, target, target->GetArmy(0), unit.army->hp, target->GetArmy(0)->hp);
        fireOrder[unit.army] = AttackInitiative(unit.army,hit);
    }
    std::stable_sort(candidates.begin(), candidates.end(), [&](const Participant &a, const Participant &b) {
        if (a.round != b.round) return a.round < b.round;
        if(isolated) {
            const int travelA=a.position!=a.source->id,travelB=b.position!=b.source->id;
            if(travelA!=travelB)return travelA<travelB;
        }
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"    std::vector<int> breakthroughTargets;
    for (size_t rankIndex : rankOrder) {
        const auto &rank=ranked[rankIndex];
        for (const auto &unit : rank.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,rank.value);
        }
        const auto &available = rank.deployment ? deployments.at(rank.target) : targets.at(rank.target);
        const bool existingFront=std::any_of(breakthroughTargets.begin(),breakthroughTargets.end(),[&](int id) {
            return id==rank.target||g_Scene.CheckAdjacent(id,rank.target)||g_Scene.CheckAdjacent(rank.target,id);
        });
        const bool primary=existingFront||breakthroughTargets.size()<2;
        std::vector<Participant> local;
        if(!primary)for(const auto &unit:available) {
            // Secondary fronts spend the troops already facing them. A distant
            // lure must not redirect the mobile reserve from both breakthroughs.
            if(unit.round==0&&(unit.position==unit.source->id||g_Scene.CheckAdjacent(unit.source->id,rank.target)))local.push_back(unit);
        }
        const auto &candidates=primary?available:local;
        // Expansion chooses exactly one cheapest unit. Allocating a losing
        // candidate cannot change that winner or its score.
        const auto assigned=[&](const Participant &unit){return allocated.count(unit.army)!=0;};
"######],
        after: r######"    std::vector<int> breakthroughTargets;
    for (size_t rankIndex : rankOrder) {
        const auto &rank=ranked[rankIndex];
        for (const auto &unit : rank.units) {
            auto &state=WriteOperationArmy(unit.army);state.opportunity=std::max(state.opportunity,rank.value);
        }
        const auto &available = rank.deployment ? deployments.at(rank.target) : targets.at(rank.target);
        const bool existingFront=std::any_of(breakthroughTargets.begin(),breakthroughTargets.end(),[&](int id) {
            return id==rank.target||g_Scene.CheckAdjacent(id,rank.target)||g_Scene.CheckAdjacent(rank.target,id);
        });
        const bool isolated=IsIsolatedGroundTarget(country,g_Scene.GetArea(rank.target));
        const bool primary=!isolated&&(existingFront||breakthroughTargets.size()<2);
        std::vector<Participant> local;
        if(!primary)for(const auto &unit:available) {
            // Secondary fronts spend the troops already facing them. A distant
            // lure must not redirect the mobile reserve from both breakthroughs.
            if(unit.round==0&&(unit.position==unit.source->id||g_Scene.CheckAdjacent(unit.source->id,rank.target)))local.push_back(unit);
        }
        const auto &candidates=primary?available:local;
        // Expansion chooses exactly one cheapest unit. Allocating a losing
        // candidate cannot change that winner or its score.
        const auto assigned=[&](const Participant &unit){return allocated.count(unit.army)!=0;};
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"    if(planningCountry!=country)return false;
    const auto found=operationTargets.find(target);if(found==operationTargets.end())return false;
    for(const auto &unit:found->second) {
        if(unit.round!=0||unit.remaining<=0||!unit.army->active||unit.army->movement<=0||!IsLandCombat(unit.army))continue;
        if(GarrisonReserved(unit.army)&&unit.position!=unit.source->id)continue;
        if(unit.position!=unit.source->id&&!DefenseAllowsDeparture(unit.source,{unit.army}))continue;
        if(unit.position==unit.source->id?g_Scene.CheckAttackable(unit.source->id,target,unit.index):
           PlanningCanMove(unit.source->id,unit.position,unit.index))return true;
    }
    return false;
}
bool GroundOccupierAvailable(CCountry *country,int target,bool cleared) {
    if(planningCountry!=country)return false;
    CArea *objective=g_Scene.GetArea(target);if(!objective||objective->info.sea)return false;
    if(!cleared) {
        const auto found=operationDeployments.find(target);if(found==operationDeployments.end())return false;
        for(const auto &unit:found->second)if(unit.round==0&&unit.army->active&&unit.army->movement>0&&
            IsLandCombat(unit.army)&&unit.army->basicAbilities->canOccupy&&!GarrisonReserved(unit.army)&&
            DefenseAllowsDeparture(unit.source,{unit.army})&&PlanningCanMove(unit.source->id,target,unit.index))return true;
        return false;
"######],
        after: r######"    if(planningCountry!=country)return false;
    const auto found=operationTargets.find(target);if(found==operationTargets.end())return false;
    for(const auto &unit:found->second) {
        if(unit.round!=0||unit.remaining<=0||!unit.army->active||unit.army->movement<=0||!IsLandCombat(unit.army))continue;
        if(GarrisonReserved(unit.army)&&unit.position!=unit.source->id)continue;
        if(unit.position!=unit.source->id&&!DefenseAllowsDeparture(unit.source,{unit.army}))continue;
        if(unit.position==unit.source->id?g_Scene.CheckAttackable(unit.source->id,target,unit.index):
           PlanningCanMove(unit.source->id,unit.position,unit.index))return true;
    }
    return false;
}
bool GroundChaseAllowed(CArmy *army,CArea *target) {
    if(!army||!IsIsolatedGroundTarget(army->country,target))return true;
    const auto order=ReadOperationOrder(army);
    if(order&&order->target==target->id)return true;
    const int source=PlanningArmyArea(army);CArea *area=source>=0?g_Scene.GetArea(source):nullptr;
    // Already available shots cost no diversion. Other troops keep their main
    // assignments; the simulated local volley owns the necessary responders.
    return area&&g_Scene.CheckAttackable(source,target->id,area->GetArmyIdx(army));
}
bool GroundOccupierAvailable(CCountry *country,int target,bool cleared) {
    if(planningCountry!=country)return false;
    CArea *objective=g_Scene.GetArea(target);if(!objective||objective->info.sea)return false;
    if(!cleared) {
        const auto found=operationDeployments.find(target);if(found==operationDeployments.end())return false;
        for(const auto &unit:found->second)if(unit.round==0&&unit.army->active&&unit.army->movement>0&&
            IsLandCombat(unit.army)&&unit.army->basicAbilities->canOccupy&&!GarrisonReserved(unit.army)&&
            DefenseAllowsDeparture(unit.source,{unit.army})&&PlanningCanMove(unit.source->id,target,unit.index))return true;
        return false;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.h",
        before: &[r######"#pragma once
#include <array>
struct CArmy;
struct CCountry;
namespace AIStrategy {
void BeginOperations(CCountry *country);
bool GarrisonReserved(CArmy *army);
bool GarrisonTransfer(CArmy *army, int target);
int ChooseGarrisonMove(CCountry *country, int &source, int &index, int &target);
int OperationAttackValue(CArmy *army, int target);
int AssignedActionCost(CArmy *army, int destination);
int UnitBattleOpportunity(CArmy *army);
bool OperationMove(CArmy *army, int &target, int &value);
std::array<int,12> ReadOperationMoveInputs(CArmy *army);
bool OperationAssigned(CArmy *army);
void CommitOperationAction(CArmy *army, int target, bool attack);
int OffensiveRecruitmentNeed(CCountry *country, int area);
bool GroundAttackAvailable(CCountry *country,int target);
bool GroundOccupierAvailable(CCountry *country,int target,bool cleared);
}
"######],
        after: r######"#pragma once
#include <array>
struct CArmy;
struct CCountry;
struct CArea;
namespace AIStrategy {
void BeginOperations(CCountry *country);
bool GarrisonReserved(CArmy *army);
bool GarrisonTransfer(CArmy *army, int target);
int ChooseGarrisonMove(CCountry *country, int &source, int &index, int &target);
int OperationAttackValue(CArmy *army, int target);
int AssignedActionCost(CArmy *army, int destination);
int UnitBattleOpportunity(CArmy *army);
bool OperationMove(CArmy *army, int &target, int &value);
std::array<int,12> ReadOperationMoveInputs(CArmy *army);
bool OperationAssigned(CArmy *army);
void CommitOperationAction(CArmy *army, int target, bool attack);
int OffensiveRecruitmentNeed(CCountry *country, int area);
bool GroundAttackAvailable(CCountry *country,int target);
bool GroundOccupierAvailable(CCountry *country,int target,bool cleared);
bool GroundChaseAllowed(CArmy *army,CArea *target);
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    const bool allied=AreDiplomaticAllies(country,area->country);
    const bool enemy=area->country&&!allied&&CanCountryInitiateAttack(country,area->country,true);
    const bool passable=!area->country||area->country==country||allied||enemy;
    return static_cast<unsigned char>((passable?1:0)|(enemy?2:0));
}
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
struct CombatArmyProfile {
    CCountry *country=nullptr;
    ArmyDef *ability=nullptr;
    std::array<int,12> values{};
    bool operator==(const CombatArmyProfile &other) const {
        return std::tie(country,ability,values)==std::tie(other.country,other.ability,other.values);
    }
};
struct CombatArmyWatch { int key=-1;CombatArmyProfile value; };
CombatArmyProfile ReadCombatArmyProfile(CArmy *army) {
    CombatArmyProfile result;result.country=army->country;result.ability=army->basicAbilities;
    result.values={{army->hp,army->maxHp,army->cards,army->level,army->exp,army->morale,army->moraleUpTurn,
                    GetArmyEventAttackBonus(army),GetArmyEventDefenceBonus(army),army->GetMaxStrength(),
                    static_cast<int>(army->IsTransport()),static_cast<int>(army->IsNavy())}};
    return result;
}
struct CombatAreaProfile {
    CCountry *owner=nullptr;
    std::array<int,4> values{};
    bool operator==(const CombatAreaProfile &other) const {
        return owner==other.owner&&values==other.values;
    }
};
struct CombatAreaWatch { int key=-1;CombatAreaProfile value; };
"######],
        after: r######"    const bool allied=AreDiplomaticAllies(country,area->country);
    const bool enemy=area->country&&!allied&&CanCountryInitiateAttack(country,area->country,true);
    const bool passable=!area->country||area->country==country||allied||enemy;
    return static_cast<unsigned char>((passable?1:0)|(enemy?2:0));
}
struct ArmyMovementProfile {
    int source=-1;
    CCountry *owner=nullptr,*country=nullptr;
    ArmyDef *ability=nullptr;
    std::array<int,9> values{};
    bool enabled=false,sea=false,active=false,navy=false,sailor=false,transport=false,crossCountry=false;
    bool operator==(const ArmyMovementProfile &other) const {
        return std::tie(source,owner,country,ability,values,enabled,sea,active,navy,sailor,transport,crossCountry)==
               std::tie(other.source,other.owner,other.country,other.ability,other.values,other.enabled,other.sea,other.active,other.navy,other.sailor,other.transport,other.crossCountry);
    }
};
struct ArmyMovementWatch { int key=-1; ArmyMovementProfile value; };
struct CombatArmyProfile {
    CCountry *country=nullptr;
    ArmyDef *ability=nullptr;
    std::array<int,12> values{};
    bool operator==(const CombatArmyProfile &other) const {
        return std::tie(country,ability,values)==std::tie(other.country,other.ability,other.values);
    }
};
struct CombatArmyWatch { int key=-1;CombatArmyProfile value; };
CombatArmyProfile ReadCombatArmyProfile(CArmy *army,bool traitsOnly=false) {
    CombatArmyProfile result;result.country=army->country;result.ability=army->basicAbilities;
    result.values={{army->hp,army->maxHp,army->cards,army->level,0,army->morale,army->moraleUpTurn,
                    GetArmyEventAttackBonus(army),GetArmyEventDefenceBonus(army),army->GetMaxStrength(),
                    static_cast<int>(army->IsTransport()),static_cast<int>(army->IsNavy())}};
    if(traitsOnly)result.values[0]=0;
    return result;
}
struct CombatAreaProfile {
    CCountry *owner=nullptr;
    std::array<int,4> values{};
    bool operator==(const CombatAreaProfile &other) const {
        return owner==other.owner&&values==other.values;
    }
};
struct CombatAreaWatch { int key=-1;CombatAreaProfile value; };
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    CArea *area=g_Scene.GetArea(id);CombatAreaProfile result;result.owner=area->country;
    result.values={{static_cast<int>(area->info.sea),static_cast<int>(area->installationType),
                    GetAreaAttackBonus(area),GetAreaDefenseBonus(area)}};
    return result;
}
// Movement profiles are independent; unit values keep complete source-area reads.
ArmyMovementProfile ReadArmyMovementProfile(CArmy *army,int id,bool futureOnly=false,bool geometryOnly=false) {
    ArmyMovementProfile result;
    CArea *area=g_Scene.GetArea(id);
    result.source=id;result.owner=area->country;result.country=army->country;result.ability=army->basicAbilities;
    result.values={{army->hp,army->maxHp,army->movement,army->cards,army->level,army->exp,army->morale,army->moraleUpTurn,
                   result.ability?result.ability->movement:0}};
    result.direction=army->direction;result.enabled=area->info.enable;result.sea=area->info.sea;result.active=army->active;
    result.navy=army->IsNavy();result.transport=army->IsTransport();
    result.sailor=result.ability&&result.ability->CanSailWithoutTransport();
    result.crossCountry=result.ability&&result.ability->crossCountry;
    // Future searches restore the next turn's budget. Spending this turn's
    // movement or yielding a unit does not change those future routes.
    if(futureOnly){result.values[2]=0;result.active=false;}
    if(geometryOnly){result.values[0]=result.values[1]=0;}
    return result;
}
struct ProjectionProfile {
"######],
        after: r######"    CArea *area=g_Scene.GetArea(id);CombatAreaProfile result;result.owner=area->country;
    result.values={{static_cast<int>(area->info.sea),static_cast<int>(area->installationType),
                    GetAreaAttackBonus(area),GetAreaDefenseBonus(area)}};
    return result;
}
// Movement profiles are independent; unit values keep complete source-area reads.
ArmyMovementProfile ReadArmyMovementProfile(CArmy *army,int id,bool futureOnly=false,bool geometryOnly=false) {
    ArmyMovementProfile result;
    CArea *area=g_Scene.GetArea(id);
    result.source=id;result.owner=area->country;result.country=army->country;result.ability=army->basicAbilities;
    result.values={{army->hp,army->maxHp,army->movement,army->cards,army->level,0,army->morale,army->moraleUpTurn,
                   result.ability?result.ability->movement:0}};
    // Experience below a level-up and sprite facing do not alter combat or routes.
    // Level, HP, movement and every effective ability remain independent inputs.
    result.enabled=area->info.enable;result.sea=area->info.sea;result.active=army->active;
    result.navy=army->IsNavy();result.transport=army->IsTransport();
    result.sailor=result.ability&&result.ability->CanSailWithoutTransport();
    result.crossCountry=result.ability&&result.ability->crossCountry;
    // Future searches restore the next turn's budget. Spending this turn's
    // movement or yielding a unit does not change those future routes.
    if(futureOnly){result.values[2]=0;result.active=false;}
    if(geometryOnly){result.values[0]=result.values[1]=0;}
    return result;
}
struct ProjectionProfile {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
    std::vector<DependencyReadStamp> dependencyReads;
    std::size_t freeDependencyRead=static_cast<std::size_t>(-1);
    std::map<CCountry *, std::vector<TransitWatch>> transit;
    std::map<CCountry *, std::vector<ApproachWatch>> approaches;
    std::unordered_map<CArmy *,ArmyMovementWatch> armyMovement;
    std::unordered_map<CArmy *,ArmyMovementWatch> futureArmyMovement;
    std::unordered_map<CArmy *,ArmyMovementWatch> futureRouteMovement;
    std::unordered_map<CArmy *,CombatArmyWatch> armyCombat;
    std::vector<CombatAreaWatch> areaCombat;
    std::vector<CombatStackWatch> combatStacks;
    std::vector<ProjectionWatch> projections;
    std::vector<int> pressureKeys;
    int nextTransitKey = 0;
    std::vector<std::pair<CCountry *,std::array<int,13>>> countryRules;
    std::set<int> pending;
    std::vector<int> changed;
    std::vector<CArmy *> changedArmies;
    std::vector<PlanningChangeSet *> changeSets;
"######],
        after: r######"    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
    std::vector<DependencyReadStamp> dependencyReads;
    std::size_t freeDependencyRead=static_cast<std::size_t>(-1);
    std::map<CCountry *, std::vector<TransitWatch>> transit;
    std::map<CCountry *, std::vector<ApproachWatch>> approaches;
    std::unordered_map<CArmy *,ArmyMovementWatch> armyMovement;
    std::unordered_map<CArmy *,ArmyMovementWatch> futureArmyMovement;
    std::unordered_map<CArmy *,ArmyMovementWatch> futureRouteMovement;
    std::unordered_map<CArmy *,CombatArmyWatch> armyCombat;
    std::unordered_map<CArmy *,CombatArmyWatch> armyCombatTraits;
    std::vector<CombatAreaWatch> areaCombat;
    std::vector<CombatStackWatch> combatStacks;
    std::vector<ProjectionWatch> projections;
    std::vector<int> pressureKeys;
    int nextTransitKey = 0;
    std::vector<std::pair<CCountry *,std::array<int,13>>> countryRules;
    std::set<int> pending;
    std::vector<int> changed;
    std::vector<CArmy *> changedArmies;
    std::vector<PlanningChangeSet *> changeSets;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        dependency.keys.emplace_back(key,observers.size()-1);
        dependency.IndexKey(index);
    }
    dependency.SwapKeys(dependency.keysRead,index);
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
        parent->children.emplace_back(child,child->parents.size());
        child->parents.emplace_back(parent,parent->children.size()-1);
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
    // Invalid parents retain their link until they reread or are evicted. Their
    // next BeginRead removes it from this reciprocal row; rebuilding a child
    // must not churn all of its consumers before those consumers are queried.
    for (const auto &child : children) {
        auto &row=child.first->parents;
        const auto moved=row.back();row[child.second]=moved;
        moved.first->children[moved.second].second=child.second;row.pop_back();
    }
    children.clear();
    if(readerSlot!=static_cast<std::size_t>(-1))Cache().dependencyReads[readerSlot].value=0;
    if(epoch!=CurrentEpoch())TrimKeys(0);
    keysRead=0;
}
std::size_t PlanningDependency::LookupKeySlot(int key) const {
    std::size_t slot=(static_cast<unsigned int>(key)*2654435761u)&(keyLookup.size()-1);
    while(keyLookup[slot]&&keys[keyLookup[slot]-1].first!=key)slot=(slot+1)&(keyLookup.size()-1);
    return slot;
}
std::size_t PlanningDependency::FindKey(int key) const {
    if(!keyLookup.empty()) {
        const auto index=keyLookup[LookupKeySlot(key)];return index?index-1:keys.size();
    }
"######],
        after: r######"        dependency.keys.emplace_back(key,observers.size()-1);
        dependency.IndexKey(index);
    }
    dependency.SwapKeys(dependency.keysRead,index);
    ++dependency.keysRead;
}
void PlanningDependency::Invalidate() {
    if (!valid) return;
    valid = false;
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
    std::size_t capacity=32;while(capacity<children.size()*2)capacity*=2;
    childLookup.assign(capacity,0);
    for(std::size_t i=0;i<children.size();++i)childLookup[LookupChildSlot(children[i].first)]=i+1;
}
void PlanningDependency::SwapChildren(std::size_t first,std::size_t second) {
    if(first==second)return;
    if(!childLookup.empty()) {
        const auto a=LookupChildSlot(children[first].first),b=LookupChildSlot(children[second].first);
        childLookup[a]=second+1;childLookup[b]=first+1;
    }
    std::swap(children[first],children[second]);
    for(auto index:{first,second}) {
        const auto &child=children[index];child.first->parents[child.second].second=index;
    }
}
void PlanningDependency::ReadChild(PlanningDependency *child) {
    if(childrenRead<children.size()&&children[childrenRead].first==child){++childrenRead;return;}
    std::size_t index=children.size();
    if(!childLookup.empty()) {
        const auto found=childLookup[LookupChildSlot(child)];if(found)index=found-1;
    } else for(std::size_t i=0;i<children.size();++i)if(children[i].first==child){index=i;break;}
    if(index<childrenRead)return;
    if(index==children.size()) {
        children.emplace_back(child,child->parents.size());child->parents.emplace_back(this,index);
        if(childLookup.empty()||children.size()*2>childLookup.size())RebuildChildLookup();
        else childLookup[LookupChildSlot(child)]=index+1;
    }
    SwapChildren(childrenRead,index);++childrenRead;
}
void PlanningDependency::TrimChildren(std::size_t keep) {
    if(keep==children.size())return;
    for(std::size_t i=keep;i<children.size();++i) {
        const auto &child=children[i];auto &row=child.first->parents;
        RemoveChildLookup(child.first);
        const auto moved=row.back();row[child.second]=moved;
        moved.first->children[moved.second].second=child.second;row.pop_back();
    }
    children.resize(keep);
    if(keep<16)childLookup.clear();
    else if(keep*8<childLookup.size())RebuildChildLookup();
}
void PlanningDependency::RemoveChildLookup(const PlanningDependency *child) {
    if(childLookup.empty())return;
    const std::size_t mask=childLookup.size()-1;
    std::size_t hole=LookupChildSlot(child),next=(hole+1)&mask;
    while(childLookup[next]) {
        const std::size_t home=((reinterpret_cast<std::uintptr_t>(children[childLookup[next]-1].first)>>4)*2654435761u)&mask;
        if(((next-home)&mask)>=((next-hole)&mask)){childLookup[hole]=childLookup[next];hole=next;}
        next=(next+1)&mask;
    }
    childLookup[hole]=0;
}
void PlanningDependency::RemoveChild(std::size_t index) {
    if(index<childrenRead){SwapChildren(index,childrenRead-1);index=--childrenRead;}
    SwapChildren(index,children.size()-1);TrimChildren(children.size()-1);
}
std::size_t PlanningDependency::LookupKeySlot(int key) const {
    std::size_t slot=(static_cast<unsigned int>(key)*2654435761u)&(keyLookup.size()-1);
    while(keyLookup[slot]&&keys[keyLookup[slot]-1].first!=key)slot=(slot+1)&(keyLookup.size()-1);
    return slot;
}
std::size_t PlanningDependency::FindKey(int key) const {
    if(!keyLookup.empty()) {
        const auto index=keyLookup[LookupKeySlot(key)];return index?index-1:keys.size();
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"void PlanningDependency::RebuildKeyLookup() {
    if(keys.size()<16){keyLookup.clear();return;}
    std::size_t capacity=32;while(capacity<keys.size()*2)capacity*=2;
    keyLookup.assign(capacity,0);
    for(std::size_t i=0;i<keys.size();++i)keyLookup[LookupKeySlot(keys[i].first)]=i+1;
}
void PlanningDependency::IndexKey(std::size_t index) {
    if(keyLookup.empty()||keys.size()*2>keyLookup.size()){RebuildKeyLookup();return;}
    keyLookup[LookupKeySlot(keys[index].first)]=index+1;
}
void PlanningDependency::SwapKeys(std::size_t first,std::size_t second) {
    if(first==second)return;
    if(!keyLookup.empty()) {
        const auto a=LookupKeySlot(keys[first].first),b=LookupKeySlot(keys[second].first);
        keyLookup[a]=second+1;keyLookup[b]=first+1;
    }
    std::swap(keys[first],keys[second]);
    auto &observers=Cache().observers;
    for(auto index:{first,second}) {
        const auto &key=keys[index];observers[PlanningKeySlot(key.first)][key.second].second=index;
    }
}
void PlanningDependency::TrimKeys(std::size_t keep) {
    if(keep==keys.size())return;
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
    RebuildKeyLookup();
}
void PlanningDependency::Clear() {
    BeginRead();TrimKeys(0);valid=false;
    for (const auto &parent : parents) {
        auto &row=parent.first->children;
        const auto moved=row.back();row[parent.second]=moved;
        moved.first->parents[moved.second].second=parent.second;row.pop_back();
    }
    parents.clear();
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
"######],
        after: r######"void PlanningDependency::RebuildKeyLookup() {
    if(keys.size()<16){keyLookup.clear();return;}
    std::size_t capacity=32;while(capacity<keys.size()*2)capacity*=2;
    keyLookup.assign(capacity,0);
    for(std::size_t i=0;i<keys.size();++i)keyLookup[LookupKeySlot(keys[i].first)]=i+1;
}
void PlanningDependency::IndexKey(std::size_t index) {
    if(keyLookup.empty()||keys.size()*2>keyLookup.size()){RebuildKeyLookup();return;}
    keyLookup[LookupKeySlot(keys[index].first)]=index+1;
}
void PlanningDependency::RemoveKeyLookup(int key) {
    if(keyLookup.empty())return;
    const std::size_t mask=keyLookup.size()-1;
    std::size_t hole=LookupKeySlot(key),next=(hole+1)&mask;
    while(keyLookup[next]) {
        const std::size_t home=(static_cast<unsigned int>(keys[keyLookup[next]-1].first)*2654435761u)&mask;
        if(((next-home)&mask)>=((next-hole)&mask)){keyLookup[hole]=keyLookup[next];hole=next;}
        next=(next+1)&mask;
    }
    keyLookup[hole]=0;
}
void PlanningDependency::SwapKeys(std::size_t first,std::size_t second) {
    if(first==second)return;
    if(!keyLookup.empty()) {
        const auto a=LookupKeySlot(keys[first].first),b=LookupKeySlot(keys[second].first);
        keyLookup[a]=second+1;keyLookup[b]=first+1;
    }
    std::swap(keys[first],keys[second]);
    auto &observers=Cache().observers;
    for(auto index:{first,second}) {
        const auto &key=keys[index];observers[PlanningKeySlot(key.first)][key.second].second=index;
    }
}
void PlanningDependency::TrimKeys(std::size_t keep) {
    if(keep==keys.size())return;
    auto &observers = Cache().observers;
    for (std::size_t i=keep;i<keys.size();++i) {
        const auto &key=keys[i];
        RemoveKeyLookup(key.first);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        for(auto &stamp:state.dependencyReads)stamp.value=0;
        readId=++state.readClock;
    }
    dependency.BeginRead(); dependency.epoch = dependency.CurrentEpoch(); dependency.valid = true;
    dependency.AttachToReader();
    priorChildren=&children;priorChildBegin=children.size();
    SetThreadPlanningReader(this);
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
    auto &reads=Cache().dependencyReads;
    for(std::size_t i=priorChildren->size();i>priorChildBegin;--i) {
        const auto &saved=(*priorChildren)[i-1];auto &stamp=reads[saved.slot];
"######],
        after: r######"        for(auto &stamp:state.dependencyReads)stamp.value=0;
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
        const auto &entry=(*priorStamps)[i];stamps[entry.first]=entry.second;
    }
    priorStamps->resize(priorStampBegin);
    auto &reads=Cache().dependencyReads;
    for(std::size_t i=priorChildren->size();i>priorChildBegin;--i) {
        const auto &saved=(*priorChildren)[i-1];auto &stamp=reads[saved.slot];
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    if(!army||state.reindex||!state.pending.empty()) { WatchPlanningMovement(area);return; }
    auto &watch=(mode==2?state.futureRouteMovement:mode==1?state.futureArmyMovement:state.armyMovement)[army];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadArmyMovementProfile(army,area,mode!=0,mode==2);}
    Watch(watch.key);WatchRules();
    movementArea=area;movementIndex=armyIndex;movementMode=mode;
}
void WatchPlanningTransit(int area, CCountry *country) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (reader) reader->WatchTransit(area,country);
}
bool WatchPlanningCombatArmy(CArmy *army) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    auto &state=Cache();
    if(!reader||!army||state.reindex||!state.pending.empty()||PlanningArmyArea(army)<0)return false;
    auto &watch=state.armyCombat[army];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadCombatArmyProfile(army);}
    reader->Watch(watch.key);reader->WatchRules();return true;
}
void WatchPlanningCombatArea(int area) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    auto &state=Cache();
    if(!reader)return;
    if(state.reindex||!state.pending.empty()||area<0||area>=state.count){PlanningArea(area);return;}
    if(state.areaCombat.empty())state.areaCombat.resize(state.count);
    auto &watch=state.areaCombat[area];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadCombatAreaProfile(area);}
    reader->Watch(watch.key);reader->WatchRules();
}
"######],
        after: r######"    if(!army||state.reindex||!state.pending.empty()) { WatchPlanningMovement(area);return; }
    auto &watch=(mode==2?state.futureRouteMovement:mode==1?state.futureArmyMovement:state.armyMovement)[army];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadArmyMovementProfile(army,area,mode!=0,mode==2);}
    Watch(watch.key);WatchRules();
    movementArea=area;movementIndex=armyIndex;movementMode=mode;
}
void WatchPlanningTransit(int area, CCountry *country) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if (reader) reader->WatchTransit(area,country);
}
static bool WatchCombatArmy(CArmy *army,bool traitsOnly) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    auto &state=Cache();
    if(!reader||!army||state.reindex||!state.pending.empty()||PlanningArmyArea(army)<0)return false;
    auto &watch=(traitsOnly?state.armyCombatTraits:state.armyCombat)[army];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadCombatArmyProfile(army,traitsOnly);}
    reader->Watch(watch.key);reader->WatchRules();return true;
}
bool WatchPlanningCombatArmy(CArmy *army) { return WatchCombatArmy(army,false); }
bool WatchPlanningCombatTraits(CArmy *army) { return WatchCombatArmy(army,true); }
void WatchPlanningCombatArea(int area) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    auto &state=Cache();
    if(!reader)return;
    if(state.reindex||!state.pending.empty()||area<0||area>=state.count){PlanningArea(area);return;}
    if(state.areaCombat.empty())state.areaCombat.resize(state.count);
    auto &watch=state.areaCombat[area];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadCombatAreaProfile(area);}
    reader->Watch(watch.key);reader->WatchRules();
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningTerritoryChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) SetArmyIndex(army,area);
    PlanningAreaChanged(area);
}
void PlanningArmyRemoved(CArmy *army) {
    PlanningAreaChanged(PlanningArmyArea(army));
    const auto combat=Cache().armyCombat.find(army);
    if(combat!=Cache().armyCombat.end()) {
        InvalidatePlanningKey(combat->second.key);Cache().armyCombat.erase(combat);
    }
    const auto movement=Cache().armyMovement.find(army);
    if(movement!=Cache().armyMovement.end()) {
        InvalidatePlanningKey(movement->second.key);Cache().armyMovement.erase(movement);
    }
    const auto future=Cache().futureArmyMovement.find(army);
    if(future!=Cache().futureArmyMovement.end()) {
"######],
        after: r######"    if (!army) return;
    auto &state = Cache();
    auto found = state.armies.find(army);
    if (found == state.armies.end()) PlanningTerritoryChanged();
    else PlanningAreaChanged(found->second);
    if (!state.reindex) SetArmyIndex(army,area);
    PlanningAreaChanged(area);
}
void PlanningArmyRemoved(CArmy *army) {
    PlanningAreaChanged(PlanningArmyArea(army));
    const auto traits=Cache().armyCombatTraits.find(army);
    if(traits!=Cache().armyCombatTraits.end()) {
        InvalidatePlanningKey(traits->second.key);Cache().armyCombatTraits.erase(traits);
    }
    const auto combat=Cache().armyCombat.find(army);
    if(combat!=Cache().armyCombat.end()) {
        InvalidatePlanningKey(combat->second.key);Cache().armyCombat.erase(combat);
    }
    const auto movement=Cache().armyMovement.find(army);
    if(movement!=Cache().armyMovement.end()) {
        InvalidatePlanningKey(movement->second.key);Cache().armyMovement.erase(movement);
    }
    const auto future=Cache().futureArmyMovement.find(army);
    if(future!=Cache().futureArmyMovement.end()) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    PlanningTerritoryChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; ++state.worldEpoch; state.reindex = true; state.spatialReady = false;
    state.radiusAreas.clear(); state.graphRanges.clear(); state.radiusCells=state.rangeCells=0;
    state.observers.clear(); state.pending.clear(); state.changed.clear(); state.changedArmies.clear();
    state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
    state.approaches.clear();
    state.armyMovement.clear();state.futureArmyMovement.clear();state.futureRouteMovement.clear();
    state.armyCombat.clear();state.areaCombat.clear();state.combatStacks.clear();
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
"######],
        after: r######"    PlanningTerritoryChanged();
}
void InvalidatePlanningState() {
    auto &state = Cache();
    ++state.epoch; ++state.worldEpoch; state.reindex = true; state.spatialReady = false;
    state.radiusAreas.clear(); state.graphRanges.clear(); state.radiusCells=state.rangeCells=0;
    state.observers.clear(); state.pending.clear(); state.changed.clear(); state.changedArmies.clear();
    state.transit.clear(); state.projections.clear(); state.pressureKeys.clear(); state.nextTransitKey = 0;
    state.approaches.clear();
    state.armyMovement.clear();state.futureArmyMovement.clear();state.futureRouteMovement.clear();
    state.armyCombat.clear();state.armyCombatTraits.clear();state.areaCombat.clear();state.combatStacks.clear();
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    }
    if (rules != state.countryRules) { InvalidatePlanningState(); state.countryRules=std::move(rules); }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        // Transit and enemy reach describe the same live board for every country.
        // Keep their keys stable until the round boundary; mutations still notify
        // the exact observers before the next planner reads them.
        if(state.round!=round) {
            ++state.worldEpoch;
            state.transit.clear();state.projections.clear();state.pressureKeys.clear();state.nextTransitKey=0;
            state.approaches.clear();state.armyMovement.clear();state.futureArmyMovement.clear();state.futureRouteMovement.clear();state.armyCombat.clear();state.areaCombat.clear();state.combatStacks.clear();
        }
        reachCache.clear(); reachCells = 0;
        ClearRoutes();
    }
    state.country = country; state.round = round; state.diplomacy = diplomacy; state.count = count;
    if (state.reindex) {
        ClearArmyIndex(); state.stationed.assign(count, {});
        for (int id = 0; id < count; ++id) IndexArea(id);
        state.reindex = false;
    }
"######],
        after: r######"    }
    if (rules != state.countryRules) { InvalidatePlanningState(); state.countryRules=std::move(rules); }
    if (state.country != country || state.round != round) {
        ++state.epoch;
        // Transit and enemy reach describe the same live board for every country.
        // Keep their keys stable until the round boundary; mutations still notify
        // the exact observers before the next planner reads them.
        if(state.round!=round) {
            ++state.worldEpoch;
            state.transit.clear();state.projections.clear();state.pressureKeys.clear();state.nextTransitKey=0;
            state.approaches.clear();state.armyMovement.clear();state.futureArmyMovement.clear();state.futureRouteMovement.clear();state.armyCombat.clear();state.armyCombatTraits.clear();state.areaCombat.clear();state.combatStacks.clear();
        }
        reachCache.clear(); reachCells = 0;
        ClearRoutes();
    }
    state.country = country; state.round = round; state.diplomacy = diplomacy; state.count = count;
    if (state.reindex) {
        ClearArmyIndex(); state.stationed.assign(count, {});
        for (int id = 0; id < count; ++id) IndexArea(id);
        state.reindex = false;
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"                if(capacity.key<0)continue;
                const bool available=AreaCanAcceptArmyKind(g_Scene.GetArea(id),kind!=0);
                if(capacity.value!=available){capacity.value=available;InvalidatePlanningKey(capacity.key);}
                capacity.current=true;
            }
        }
    }
    // Resolve the new live index first: removed units must never be dereferenced.
    // Changing a different member of a stack does not change this unit's route.
    for(CArmy *army:changedArmies) {
        const auto combat=state.armyCombat.find(army);
        if(combat!=state.armyCombat.end()) {
            if(state.armies.find(army)==state.armies.end()) {
                InvalidatePlanningKey(combat->second.key);state.armyCombat.erase(combat);
            } else {
                const auto value=ReadCombatArmyProfile(army);
                if(!(combat->second.value==value)){combat->second.value=value;InvalidatePlanningKey(combat->second.key);}
            }
        }
        const auto live=state.armies.find(army);
        for(int mode:{0,1,2}) {
            auto &table=mode==2?state.futureRouteMovement:mode==1?state.futureArmyMovement:state.armyMovement;
            const auto watched=table.find(army);
            if(watched==table.end())continue;
            if(live==state.armies.end()) {
                InvalidatePlanningKey(watched->second.key);table.erase(watched);continue;
            }
            const auto value=ReadArmyMovementProfile(army,live->second,mode!=0,mode==2);
"######],
        after: r######"                if(capacity.key<0)continue;
                const bool available=AreaCanAcceptArmyKind(g_Scene.GetArea(id),kind!=0);
                if(capacity.value!=available){capacity.value=available;InvalidatePlanningKey(capacity.key);}
                capacity.current=true;
            }
        }
    }
    // Resolve the new live index first: removed units must never be dereferenced.
    // Changing a different member of a stack does not change this unit's route.
    for(CArmy *army:changedArmies) {
        for(bool traitsOnly:{false,true}) {
        auto &table=traitsOnly?state.armyCombatTraits:state.armyCombat;
        const auto combat=table.find(army);
        if(combat!=table.end()) {
            if(state.armies.find(army)==state.armies.end()) {
                InvalidatePlanningKey(combat->second.key);table.erase(combat);
            } else {
                const auto value=ReadCombatArmyProfile(army,traitsOnly);
                if(!(combat->second.value==value)){combat->second.value=value;InvalidatePlanningKey(combat->second.key);}
            }
        }
        }
        const auto live=state.armies.find(army);
        for(int mode:{0,1,2}) {
            auto &table=mode==2?state.futureRouteMovement:mode==1?state.futureArmyMovement:state.armyMovement;
            const auto watched=table.find(army);
            if(watched==table.end())continue;
            if(live==state.armies.end()) {
                InvalidatePlanningKey(watched->second.key);table.erase(watched);continue;
            }
            const auto value=ReadArmyMovementProfile(army,live->second,mode!=0,mode==2);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    const auto &moves=PlanningReachableMoves(source,armyIndex);
    const auto found=std::lower_bound(moves.begin(),moves.end(),std::make_pair(target,0));
    return found!=moves.end()&&found->first==target&&found->second>0;
}

bool PlanningCanContainArmy(CArea *area,CArmy *army) {
    auto &state=Cache();
    // Transit snapshots are current after BeginPlanningState. Queries during
    // live mutations and callers outside dependency tracking use the runtime check.
    auto reader=CurrentPlanningReader();
    if(!reader||state.reindex||!state.pending.empty()||area->id<0||area->id>=state.count)
        return area->CanContainArmy(army);
    reader->WatchTransit(area->id,army?army->country:nullptr);
    if(!AreaSupportsArmyKind(area,army))return false;
    return reader->HasArmySpace(area->id,army->country,army->IsNavy());
}

const std::vector<RouteNode> &PlanningRoutes(int sourceId, int armyIndex) {
    static const std::vector<RouteNode> empty;
    CArea *source = g_Scene.GetArea(sourceId);
    CArmy *army = source ? source->GetArmy(armyIndex) : nullptr;
    if (!army || !army->active || army->movement <= 0) return empty;
"######],
        after: r######"    const auto &moves=PlanningReachableMoves(source,armyIndex);
    const auto found=std::lower_bound(moves.begin(),moves.end(),std::make_pair(target,0));
    return found!=moves.end()&&found->first==target&&found->second>0;
}

bool PlanningCanContainArmy(CArea *area,CArmy *army) {
    auto &state=Cache();
    // Transit snapshots are current after BeginPlanningState. Queries during
    // live mutations and callers outside dependency tracking use the runtime check.
    auto reader=CurrentPlanningReader();
    if(!reader||state.reindex||!state.pending.empty()||area->id<0||area->id>=state.count) {
        // A planner may read live state while an identity/event edit is pending.
        // That fallback still belongs to the caller's cached result; retain the
        // full area dependency until granular capacity snapshots are current.
        if(reader&&area->id>=0)PlanningArea(area->id);
        return area->CanContainArmy(army);
    }
    reader->WatchTransit(area->id,army?army->country:nullptr);
    if(!AreaSupportsArmyKind(area,army))return false;
    return reader->HasArmySpace(area->id,army->country,army->IsNavy());
}

const std::vector<RouteNode> &PlanningRoutes(int sourceId, int armyIndex) {
    static const std::vector<RouteNode> empty;
    CArea *source = g_Scene.GetArea(sourceId);
    CArmy *army = source ? source->GetArmy(armyIndex) : nullptr;
    if (!army || !army->active || army->movement <= 0) return empty;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"    void Clear();
    // Callback context must remain valid through Clear() and destruction.
    void OnInvalidate(void (*callback)(void *),void *context) { invalidated=callback; invalidationContext=context; }
private:
    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::vector<std::pair<int,std::size_t>> keys;
    std::vector<std::size_t> keyLookup;
    std::vector<std::pair<PlanningDependency *,std::size_t>> parents, children;
    std::size_t keysRead=0;
    void BeginRead();
    void TrimKeys(std::size_t keep);
    std::size_t LookupKeySlot(int key) const;
    std::size_t FindKey(int key) const;
    void RebuildKeyLookup();
    void IndexKey(std::size_t index);
    void SwapKeys(std::size_t first,std::size_t second);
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
"######],
        after: r######"    void Clear();
    // Callback context must remain valid through Clear() and destruction.
    void OnInvalidate(void (*callback)(void *),void *context) { invalidated=callback; invalidationContext=context; }
private:
    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::vector<std::pair<int,std::size_t>> keys;
    std::vector<std::size_t> keyLookup;
    std::vector<std::pair<PlanningDependency *,std::size_t>> parents, children;
    std::vector<std::size_t> childLookup;
    std::size_t keysRead=0,childrenRead=0;
    void BeginRead();
    void TrimKeys(std::size_t keep);
    std::size_t LookupKeySlot(int key) const;
    std::size_t FindKey(int key) const;
    void RebuildKeyLookup();
    void IndexKey(std::size_t index);
    void RemoveKeyLookup(int key);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"void PlanningObjectiveChanged(int area);
void WatchPlanningDefense(int area);
void PlanningDefenseChanged(int area);
void WatchPlanningInitialDefense(int area);
void PlanningInitialDefenseChanged(int area);
void WatchPlanningMovement(int area);
// Movement-only dependencies do not replace source-area dependencies for unit values.
void WatchPlanningArmyMovement(int area, int armyIndex);
void WatchPlanningFutureArmyMovement(int area, int armyIndex);
bool WatchPlanningCombatArmy(CArmy *army);
void WatchPlanningCombatArea(int area);
CArea *PlanningCombatStack(int area);
CArea *PlanningArmySource(CArmy *army);
void WatchPlanningTransit(int area, CCountry *country);
// Bits 1/2 describe land passability/enemy seeds for allied advance distance fields.
unsigned char PlanningApproachClass(int area, CCountry *country);
void WatchPlanningProjection(int area);
void WatchPlanningThreat(int area);
void WatchPlanningPressure(int area);
void PlanningContactsChanged(int area);
"######],
        after: r######"void PlanningObjectiveChanged(int area);
void WatchPlanningDefense(int area);
void PlanningDefenseChanged(int area);
void WatchPlanningInitialDefense(int area);
void PlanningInitialDefenseChanged(int area);
void WatchPlanningMovement(int area);
// Movement-only dependencies do not replace source-area dependencies for unit values.
void WatchPlanningArmyMovement(int area, int armyIndex);
void WatchPlanningFutureArmyMovement(int area, int armyIndex);
bool WatchPlanningCombatArmy(CArmy *army);
// Hypothetical combat supplies HP explicitly; other combat inputs stay live.
bool WatchPlanningCombatTraits(CArmy *army);
void WatchPlanningCombatArea(int area);
CArea *PlanningCombatStack(int area);
CArea *PlanningArmySource(CArmy *army);
void WatchPlanningTransit(int area, CCountry *country);
// Bits 1/2 describe land passability/enemy seeds for allied advance distance fields.
unsigned char PlanningApproachClass(int area, CCountry *country);
void WatchPlanningProjection(int area);
void WatchPlanningThreat(int area);
void WatchPlanningPressure(int area);
void PlanningContactsChanged(int area);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"};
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
std::set<int> changedThreats;
std::uint64_t forecastEpoch = 0;
std::uint64_t reachWorldEpoch = 0;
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
    std::set<int> changed;
    void Clear() {
        ordinary=true;values.clear();contacts.clear();armies.clear();owners.clear();
        reach.clear();applied.clear();changed.clear();
    }
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
        values.swap(threats);contacts.swap(threatContacts);armies.swap(areaThreatArmies);
        owners.swap(forecastOwners);reach.swap(enemyReach);applied.swap(appliedForecasts);
        changed.swap(changedThreats);
    }
};
ThreatLayer ordinaryThreats;

const std::vector<ContactState> &ReadThreatContacts(int area,int horizon) {
    WatchPlanningThreat(area);
    static const std::vector<ContactState> empty;
    const int count=static_cast<int>(areaThreatArmies.size());
    if(area<0||area>=count||horizon<0||horizon>1)return empty;
    return threatContacts[horizon*count+area];
"######],
        after: r######"};
struct Contribution { int key, power, likely; bool capture; };
struct ForecastOwner {
    CArmy *army;
    Contribution part;
    ContactState contact;
};
struct ArmyForecast {
    PlanningDependency dependency;
    std::vector<Contribution> contributions;
    std::vector<int> targetWeights;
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
    }
    void clear() { for(int id:ids)present[id]=0;ids.clear();ordered=true; }
    void swap(ChangedThreatAreas &other) { ids.swap(other.ids);present.swap(other.present);std::swap(ordered,other.ordered); }
    std::vector<int>::const_iterator begin() { if(!ordered){std::sort(ids.begin(),ids.end());ordered=true;}return ids.begin(); }
    std::vector<int>::const_iterator end() const { return ids.end(); }
} changedThreats;
std::vector<std::vector<ThreatContact>> resolvedThreatContacts;
std::vector<unsigned char> resolvedThreatReady;
std::uint64_t forecastEpoch = 0;
std::uint64_t reachWorldEpoch = 0;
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
        values.swap(threats);contacts.swap(threatContacts);armies.swap(areaThreatArmies);
        owners.swap(forecastOwners);reach.swap(enemyReach);applied.swap(appliedForecasts);
        changed.swap(changedThreats);
        resolved.swap(resolvedThreatContacts);ready.swap(resolvedThreatReady);
    }
};
ThreatLayer ordinaryThreats;

const std::vector<ContactState> &ReadThreatContacts(int area,int horizon) {
    WatchPlanningThreat(area);
    static const std::vector<ContactState> empty;
    const int count=static_cast<int>(areaThreatArmies.size());
    if(area<0||area>=count||horizon<0||horizon>1)return empty;
    return threatContacts[horizon*count+area];
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key%count);
    }
    auto &reached=enemyReach[army];
    size_t reachedCount=0;
    bool footprintChanged=!applied.footprintReady;
    auto nextContact=reach.contacts.begin();
    for(const auto &part:forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        ContactState contact{army,reach.source,-1,0,0,false,false,-1,0,0};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
            contact=ContactState{army,reach.source,value.position,value.movement,value.hp,value.occupy,value.moveOnly,
                value.capturePosition,value.captureMovement,value.captureHp};
        }
        ForecastOwner entry{army,part,contact};
        if(owner==owners.end()||owner->army!=army) {
            owners.insert(owner,std::move(entry));changedThreats.insert(part.key%count);
        } else if(owner->contact!=contact||
            std::tie(owner->part.power,owner->part.likely,owner->part.capture)!=
            std::tie(part.power,part.likely,part.capture)) {
            *owner=std::move(entry);changedThreats.insert(part.key%count);
        }
        if(part.key<count) {
            if(reachedCount==reached.size()){reached.push_back(part.key);footprintChanged=true;}
            else if(reached[reachedCount]!=part.key){reached[reachedCount]=part.key;footprintChanged=true;}
            ++reachedCount;
        }
    }
    if(reachedCount!=reached.size()){reached.resize(reachedCount);footprintChanged=true;}
    if(footprintChanged) {
        PlanningReadScope publish(applied.footprint);applied.footprintReady=true;
    }
    applied.forecast=&forecast;applied.revision=forecast.revision;applied.contributions=forecast.contributions;
    forecast.appliedRevision[layer]=forecast.revision;
}

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
"######],
        after: r######"        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key%count);
    }
    auto &reached=enemyReach[army];
    size_t reachedCount=0;
    bool footprintChanged=!applied.footprintReady;
    auto nextContact=reach.contacts.begin();
    size_t previousIndex=0,contactIndex=0;
    applied.contacts.resize(std::max(applied.contacts.size(),forecast.contributions.size()));
    for(const auto &part:forecast.contributions) {
        ContactState contact{army,reach.source,-1,0,0,false,false,-1,0,0};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
            contact=ContactState{army,reach.source,value.position,value.movement,value.hp,value.occupy,value.moveOnly,
                value.capturePosition,value.captureMovement,value.captureHp};
        }
        while(previousIndex<applied.contributions.size()&&applied.contributions[previousIndex].key<part.key)++previousIndex;
        // Unchanged contributors already occupy the owner row. The aligned
        // contact snapshot avoids another search in every target's army list.
        const bool unchanged=previousIndex==contactIndex&&previousIndex<applied.contributions.size()&&
            applied.contributions[previousIndex].key==part.key&&applied.contacts[contactIndex]==contact&&
            std::tie(applied.contributions[previousIndex].power,applied.contributions[previousIndex].likely,
                     applied.contributions[previousIndex].capture)==std::tie(part.power,part.likely,part.capture);
        if(!unchanged) {
            auto &owners=forecastOwners[part.key];
            const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
                [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
            ForecastOwner entry{army,part,contact};
            if(owner==owners.end()||owner->army!=army) {
                owners.insert(owner,std::move(entry));changedThreats.insert(part.key%count);
            } else if(owner->contact!=contact||
                std::tie(owner->part.power,owner->part.likely,owner->part.capture)!=
                std::tie(part.power,part.likely,part.capture)) {
                *owner=std::move(entry);changedThreats.insert(part.key%count);
            }
        }
        applied.contacts[contactIndex++]=contact;
        if(part.key<count) {
            if(reachedCount==reached.size()){reached.push_back(part.key);footprintChanged=true;}
            else if(reached[reachedCount]!=part.key){reached[reachedCount]=part.key;footprintChanged=true;}
            ++reachedCount;
        }
    }
    applied.contacts.resize(contactIndex);
    if(reachedCount!=reached.size()){reached.resize(reachedCount);footprintChanged=true;}
    if(footprintChanged) {
        PlanningReadScope publish(applied.footprint);applied.footprintReady=true;
    }
    applied.forecast=&forecast;applied.revision=forecast.revision;applied.contributions=forecast.contributions;
    forecast.appliedRevision[layer]=forecast.revision;
}

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, nextMovement(target));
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
        CArea *area = g_Scene.GetArea(id);
        WatchPlanningProjection(id);
        if (area->country == country) {
            // Only our targets contribute weight. Other countries' health and
            // movement cannot change it; ownership changes still invalidate it.
            const auto contact=reach.FindContact(key);
            CArea *position=contact?g_Scene.GetArea(contact->position):source;
            targetWeights[targetIndex]=ForecastTargetWeight(country,source,army,area,position);
            totalWeight[key/count]+=targetWeights[targetIndex];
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

void UpdateThreats(int count,ThreatSnapshots *previous=nullptr) {
"######],
        after: r######"            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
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
    }
    long long totalWeight[2]{};
    auto &targetWeights=projection.targetWeights;
    targetWeights.assign(reach.targets.size(),0);
    auto nextWeightedContact=reach.contacts.begin();
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = g_Scene.GetArea(id);
        WatchPlanningProjection(id);
        if (area->country == country) {
            // Only our targets contribute weight. Other countries' health and
            // movement cannot change it; ownership changes still invalidate it.
            while(nextWeightedContact!=reach.contacts.end()&&nextWeightedContact->first<key)++nextWeightedContact;
            const auto contact=nextWeightedContact!=reach.contacts.end()&&nextWeightedContact->first==key?&nextWeightedContact->second:nullptr;
            CArea *position=contact?g_Scene.GetArea(contact->position):source;
            targetWeights[targetIndex]=ForecastTargetWeight(country,source,army,area,position);
            totalWeight[key/count]+=targetWeights[targetIndex];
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
    ApplyForecast(army,projection,reach);
}

struct ThreatSnapshot {
    Threat value;
    std::vector<ContactState> contacts, nextContacts;
};
using ThreatSnapshots=std::map<int,ThreatSnapshot>;

void UpdateThreats(int count,ThreatSnapshots *previous=nullptr) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            auto saved=previous->emplace(id,ThreatSnapshot{});
            if(saved.second) {
                saved.first->second.value=threats[id];
                saved.first->second.contacts=threatContacts[id];
                saved.first->second.nextContacts=threatContacts[count+id];
            }
        }
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            auto &contacts=threatContacts[key];contacts.clear();contacts.reserve(forecastOwners[key].size());
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part.power);
"######],
        after: r######"            auto saved=previous->emplace(id,ThreatSnapshot{});
            if(saved.second) {
                saved.first->second.value=threats[id];
                saved.first->second.contacts=threatContacts[id];
                saved.first->second.nextContacts=threatContacts[count+id];
            }
        }
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            resolvedThreatReady[key]=0;
            auto &contacts=threatContacts[key];contacts.clear();contacts.reserve(forecastOwners[key].size());
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part.power);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if(reachWorldEpoch!=PlanningWorldEpoch()) {
        reachForecasts.clear();reachWorldEpoch=PlanningWorldEpoch();
    }
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
        ordinaryThreats.Clear();
        ordinaryThreats.values.resize(count);ordinaryThreats.contacts.resize(count*2);
        ordinaryThreats.armies.resize(count);ordinaryThreats.owners.resize(count*2);
    }
    RefreshAirborneThreats(country);
    if(fresh)captureRelief.clear();
    if (fresh || victoryRevision != VictoryPriorityRevision()) {
        victoryRevision = VictoryPriorityRevision();
        for (int id = 0; id < count; ++id) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
"######],
        after: r######"    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if(reachWorldEpoch!=PlanningWorldEpoch()) {
        reachForecasts.clear();reachWorldEpoch=PlanningWorldEpoch();
    }
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        resolvedThreatContacts.assign(count*2,{});resolvedThreatReady.assign(count*2,0);
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
        ordinaryThreats.Clear();
        ordinaryThreats.values.resize(count);ordinaryThreats.contacts.resize(count*2);
        ordinaryThreats.resolved.resize(count*2);ordinaryThreats.ready.resize(count*2,0);
        ordinaryThreats.armies.resize(count);ordinaryThreats.owners.resize(count*2);
    }
    RefreshAirborneThreats(country);
    if(fresh)captureRelief.clear();
    if (fresh || victoryRevision != VictoryPriorityRevision()) {
        victoryRevision = VictoryPriorityRevision();
        for (int id = 0; id < count; ++id) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"bool ReadPlanningObjective(CCountry *country,int area,int &value) {
    // A successful read records the key used by persistent movement decisions.
    if(!objectivesReady||country!=planningCountry||area<0||area>=static_cast<int>(objectiveValues.size()))return false;
    WatchPlanningObjective(area);value=objectiveValues[area];return true;
}

int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
    std::vector<ThreatContact> result;
    const auto &contacts=ReadThreatContacts(area,horizon);
    result.reserve(contacts.size());
    for (const auto &contact : contacts) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back(ResolveThreatContact(contact));
    }
    return result;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningTransit(id, country); WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
"######],
        after: r######"bool ReadPlanningObjective(CCountry *country,int area,int &value) {
    // A successful read records the key used by persistent movement decisions.
    if(!objectivesReady||country!=planningCountry||area<0||area>=static_cast<int>(objectiveValues.size()))return false;
    WatchPlanningObjective(area);value=objectiveValues[area];return true;
}

int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
const std::vector<ThreatContact> &EnemyContactView(int area,int horizon) {
    const auto &contacts=ReadThreatContacts(area,horizon);
    static const std::vector<ThreatContact> empty;
    const int count=static_cast<int>(areaThreatArmies.size());
    if(area<0||area>=count||horizon<0||horizon>1)return empty;
    const int key=horizon*count+area;
    if(resolvedThreatReady[key])return resolvedThreatContacts[key];
    auto &result=resolvedThreatContacts[key];result.clear();
    result.reserve(contacts.size());
    for (const auto &contact : contacts) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back(ResolveThreatContact(contact));
    }
    resolvedThreatReady[key]=1;return result;
}
std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
    return EnemyContactView(area,horizon);
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningTransit(id, country); WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.h",
        before: &[r######"    CArea *source; CArea *position; CArmy *army; int movement;
    int hp; bool occupy, moveOnly;
    CArea *capturePosition = nullptr;
    int captureMovement = 0, captureHp = 0;
    ThreatContact(CArea *source, CArea *position, CArmy *army, int movement,
                  int hp, bool occupy, bool moveOnly = false)
        : source(source), position(position), army(army), movement(movement),
          hp(hp), occupy(occupy), moveOnly(moveOnly) {}
};
std::vector<ThreatContact> EnemyContacts(int area, int horizon = 0);
struct DefenseUnit {
    CArmy *army; int arrival, hp;
    DefenseUnit(CArmy *army, int arrival = 0, int hp = -1) : army(army), arrival(arrival), hp(hp) {}
};
struct DefenseForecast { int danger = 0, fall = 0; };
DefenseForecast AssessDefense(CArea *area, const std::vector<DefenseUnit> &guards, int turns, int removedSource = -1);
bool DefenseAllowsDeparture(CArea *area, const std::vector<CArmy *> &leaving, int removedSource = -1);
bool HigherPriorityDefense(CArea *source, CArea *target);
int DefenseDamageRisk(CArea *area, CArmy *army, int remainingHp, int removedSource = -1);
void RecordDefenseAllocation(CArea *area, const std::vector<DefenseUnit> &guards);
"######],
        after: r######"    CArea *source; CArea *position; CArmy *army; int movement;
    int hp; bool occupy, moveOnly;
    CArea *capturePosition = nullptr;
    int captureMovement = 0, captureHp = 0;
    ThreatContact(CArea *source, CArea *position, CArmy *army, int movement,
                  int hp, bool occupy, bool moveOnly = false)
        : source(source), position(position), army(army), movement(movement),
          hp(hp), occupy(occupy), moveOnly(moveOnly) {}
};
std::vector<ThreatContact> EnemyContacts(int area, int horizon = 0);
// Borrow until the next threat-layer update; the owning API remains available to MOD callers.
const std::vector<ThreatContact> &EnemyContactView(int area, int horizon = 0);
struct DefenseUnit {
    CArmy *army; int arrival, hp;
    DefenseUnit(CArmy *army, int arrival = 0, int hp = -1) : army(army), arrival(arrival), hp(hp) {}
};
struct DefenseForecast { int danger = 0, fall = 0; };
DefenseForecast AssessDefense(CArea *area, const std::vector<DefenseUnit> &guards, int turns, int removedSource = -1);
bool DefenseAllowsDeparture(CArea *area, const std::vector<CArmy *> &leaving, int removedSource = -1);
bool HigherPriorityDefense(CArea *source, CArea *target);
int DefenseDamageRisk(CArea *area, CArmy *army, int remainingHp, int removedSource = -1);
void RecordDefenseAllocation(CArea *area, const std::vector<DefenseUnit> &guards);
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
#include <queue>

namespace AIStrategy {
void RangedSafety::TouchDamage(DamageSnapshot &entry) {
    if(newestDamage==&entry)return;
    if(entry.older)entry.older->newer=entry.newer;
    else if(oldestDamage==&entry)oldestDamage=entry.newer;
    if(entry.newer)entry.newer->older=entry.older;
    entry.older=newestDamage;entry.newer=nullptr;
    if(newestDamage)newestDamage->newer=&entry;else oldestDamage=&entry;
"######],
        after: r######"#include "easytech.h"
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
    entry.older=newestDamage;entry.newer=nullptr;
    if(newestDamage)newestDamage->newer=&entry;else oldestDamage=&entry;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"    if (!country) return;
    WatchPlanningRules();
    if(vacated)WatchPlanningThreat(vacated->id);
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    static thread_local std::vector<int> remaining;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    remaining.resize(count); visited.resize(count, 0);
    std::vector<int> sources;
    const auto vacatedThreats=vacated&&reusePlanning?EnemyContacts(vacated->id):std::vector<ThreatContact>{};
    if (vacated) {
        for(const auto &entry:vacatedThreats)sources.push_back(entry.source->id);
        const auto affected = contacts.find(vacated->id);
        if (affected != contacts.end()) for (const auto &entry : affected->second)
            sources.push_back(entry.source->id);
        std::sort(sources.begin(), sources.end());
        sources.erase(std::unique(sources.begin(), sources.end()), sources.end());
    } else {
        for (int id = 0; id < count; ++id) if (known(id)) sources.push_back(id);
    }
"######],
        after: r######"    if (!country) return;
    WatchPlanningRules();
    if(vacated)WatchPlanningThreat(vacated->id);
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    static thread_local std::vector<int> remaining;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    remaining.resize(count); visited.resize(count, 0);
    std::vector<int> sources;
    const auto &vacatedThreats=EnemyContactView(vacated&&reusePlanning?vacated->id:-1);
    if (vacated) {
        for(const auto &entry:vacatedThreats)sources.push_back(entry.source->id);
        const auto affected = contacts.find(vacated->id);
        if (affected != contacts.end()) for (const auto &entry : affected->second)
            sources.push_back(entry.source->id);
        std::sort(sources.begin(), sources.end());
        sources.erase(std::unique(sources.begin(), sources.end()), sources.end());
    } else {
        for (int id = 0; id < count; ++id) if (known(id)) sources.push_back(id);
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated || movement.CanTransitThrough(next);
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
                WatchPlanningThreat(entry.first);
                if (vacated && result.find(entry.first) == result.end()) {
                    if (reusePlanning && !contacts.count(entry.first)) for (const auto &contact : EnemyContacts(entry.first))
                        if(!contact.moveOnly)contacts[entry.first].push_back({contact.source, contact.position, contact.army, contact.movement,contact.hp});
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
                auto &list = result[entry.first];
                auto old = std::find_if(list.begin(), list.end(), [&](const Contact &c) { return c.army == army; });
                if (old == list.end()) list.push_back(entry.second); else *old = entry.second;
            }
        }
    }
"######],
        after: r######"                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated || movement.CanTransitThrough(next);
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
                WatchPlanningThreat(entry.first);
                if (vacated && result.find(entry.first) == result.end()) {
                    if (reusePlanning && !contacts.count(entry.first)) for (const auto &contact : EnemyContactView(entry.first))
                        if(!contact.moveOnly)contacts[entry.first].push_back({contact.source, contact.position, contact.army, contact.movement,contact.hp});
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
                auto &list = result[entry.first];
                auto old = std::find_if(list.begin(), list.end(), [&](const Contact &c) { return c.army == army; });
                if (old == list.end()) list.push_back(entry.second); else *old = entry.second;
            }
        }
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"        return source;
    }
    const auto found=positions.find(army);
    return found==positions.end()?nullptr:found->second;
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        WatchPlanningThreat(area);
        const auto inserted=contacts.emplace(area,std::vector<Contact>{});
        if(inserted.second)for(const auto &entry:EnemyContacts(area))
            if(!entry.moveOnly)inserted.first->second.push_back({entry.source,entry.position,entry.army,entry.movement,entry.hp});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    CArea *source = SourceOf(departing);
    if (source && source->id != area && source->armyCount == 1 &&
        !source->armyDrafting && !source->armyMovingIn && !source->armyMovingToFront) {
        CArea *vacated = source;
        if (reusePlanning && !contacts.count(vacated->id)) for (const auto &entry : EnemyContacts(vacated->id))
            if(!entry.moveOnly)contacts[vacated->id].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected=vacatedContacts.emplace(std::piecewise_construct,std::forward_as_tuple(vacated->id),std::tuple<>()).first;
        }
        auto &cached=projected->second;
        if(!cached.dependency.Valid()) {
            PlanningReadScope read(cached.dependency);
            vacatedCells-=cached.cells;cached.contacts.clear();cached.cells=0;
            Build(vacated,cached.contacts);
"######],
        after: r######"        return source;
    }
    const auto found=positions.find(army);
    return found==positions.end()?nullptr:found->second;
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        WatchPlanningThreat(area);
        const auto inserted=contacts.emplace(area,std::vector<Contact>{});
        if(inserted.second)for(const auto &entry:EnemyContactView(area))
            if(!entry.moveOnly)inserted.first->second.push_back({entry.source,entry.position,entry.army,entry.movement,entry.hp});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    CArea *source = SourceOf(departing);
    if (source && source->id != area && source->armyCount == 1 &&
        !source->armyDrafting && !source->armyMovingIn && !source->armyMovingToFront) {
        CArea *vacated = source;
        if (reusePlanning && !contacts.count(vacated->id)) for (const auto &entry : EnemyContactView(vacated->id))
            if(!entry.moveOnly)contacts[vacated->id].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected=vacatedContacts.emplace(std::piecewise_construct,std::forward_as_tuple(vacated->id),std::tuple<>()).first;
        }
        auto &cached=projected->second;
        if(!cached.dependency.Valid()) {
            PlanningReadScope read(cached.dependency);
            vacatedCells-=cached.cells;cached.contacts.clear();cached.cells=0;
            Build(vacated,cached.contacts);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningRules();PlanningCombatStack(position->id);
    if(incoming){PlanningArmySource(incoming);WatchPlanningCombatArmy(incoming);}
    cached.value=ComputeFormationScreen(position,incoming);return cached.value;
}

CArmy *RangedSafety::ComputeFormationScreen(CArea *position,CArmy *incoming) {
    if(!position||position->country!=country)return nullptr;
    if(Contacts(position->id,incoming).empty())return nullptr;
    auto risk=[&](CArmy *front) {
        long long total=0;
        if(incoming&&position->GetArmyIdx(incoming)<0)
            total+=Risk(position,incoming,front,nullptr,nullptr,incoming);
        for(int i=0;i<position->armyCount;++i) {
            CArmy *unit=position->GetArmy(i);
            total+=Risk(position,unit,front,nullptr,nullptr,incoming);
        }
        return total;
    };
    long long least=risk(incoming);
    CArmy *best=nullptr;
    for(int i=0;i<position->armyCount;++i) {
        CArmy *guard=position->GetArmy(i);
        if(!guard||guard==incoming||guard->hp<=0||guard->country!=country||
           guard->IsTransport()||(guard->HasCard(COMMANDER)&&IsLowHealth(guard,0.4f)))continue;
        const long long next=risk(guard);
        if(next<least){least=next;best=guard;}
    }
    return best;
}

int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI establishes the final formation before yielding the country turn;
    // outgoing attacks still take their own immediate counterattack normally.
    CArmy *screen=FormationScreen(position,incoming);
"######],
        after: r######"    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningRules();PlanningCombatStack(position->id);
    if(incoming){PlanningArmySource(incoming);WatchPlanningCombatArmy(incoming);}
    cached.value=ComputeFormationScreen(position,incoming);return cached.value;
}

CArmy *RangedSafety::ComputeFormationScreen(CArea *position,CArmy *incoming) {
    if(!position||position->country!=country)return nullptr;
    if(Contacts(position->id,incoming).empty())return nullptr;
    auto risk=[&](CArmy *front,long long upper) {
        long long total=0;
        if(incoming&&position->GetArmyIdx(incoming)<0)
            total+=Risk(position,incoming,front,nullptr,nullptr,incoming);
        // Each loss is nonnegative. Once a candidate cannot improve the current
        // formation, its unread suffix cannot change the winner or tie order.
        for(int i=0;i<position->armyCount&&total<upper;++i) {
            CArmy *unit=position->GetArmy(i);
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
    CArmy *screen=FormationScreen(position,incoming);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    CArmy *mutableArmy = const_cast<CArmy *>(army);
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

bool IsFighter(const CArmy *army) {
    if (!IsAirCombat(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("fighter") != std::string::npos ||
           name.find("interceptor") != std::string::npos ||
"######],
        after: r######"    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
        mutableArmy->IsTransport()) return false;
    return army->basicAbilities->id == ROCKET ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ARTILLERY ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET ||
           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE ||
           army->basicAbilities->UsesCombatRadius();
}

int GroundUnitRole(ArmyDef *ability,CCountry *country) {
    if(!ability||ability->IsNavy()||ability->IsAirForce()||ability->IsTransport()||ability->hp<=0)return 0;
    if(ability->attackClass==ARMY_ATTACK_ARTILLERY||ability->attackClass==ARMY_ATTACK_ROCKET||
       ability->targetingMode==ARMY_TARGET_RANGE||ability->UsesCombatRadius())return 3;
    if(ability->retainMovementOnKill||ability->id==TANK||ability->id==HEAVY_TANK)return 2;
    // MOD units need not keep vanilla names or IDs. Compare their actual fire
    // and durability with the same nation's basic infantry, not absolute stats.
    ArmyDef *light=CObjectDef::Instance()->GetArmyDef(INFANTRY,country?country->name:"others");
    if(light&&light!=ability) {
        const double hp=ability->hp/std::max(0.1f,ability->receivedDamageMultiplier);
        const double baseHp=light->hp/std::max(0.1f,light->receivedDamageMultiplier);
        const double fire=(ability->minAttack+ability->maxAttack)*ability->attackMultiplier;
        const double baseFire=(light->minAttack+light->maxAttack)*light->attackMultiplier;
        if(hp>=baseHp*1.5&&fire>=baseFire*1.5)return 2;
    }
    return 1;
}

static bool ComputeIsolatedGroundTarget(CCountry *country,CArea *target) {
    if(!target||target->info.sea||target->armyCount!=1||!IsEnemy(country,target)||
       target->info.areaType!=NORMAL||target->info.constructionType!=NO_CONSTRUCTION||VictoryAreaValue(target)>0)return false;
    PlanningArea(target->id);
    CArmy *bait=target->GetArmy(0);
    for(const auto &contact:EnemyContactView(target->id,0)) {
        if(contact.army!=bait&&contact.army->hp>0&&
           (contact.army->country==bait->country||AreDiplomaticAllies(contact.army->country,bait->country)))return false;
    }
    return true;
}

bool IsIsolatedGroundTarget(CCountry *country,CArea *target) {
    if(!target)return false;
    struct Cached { PlanningDependency dependency;bool isolated=false; };
    static std::map<int,Cached> cache;static CCountry *owner=nullptr;static std::uint64_t epoch=0;
    if(owner!=country||epoch!=PlanningEpoch()){cache.clear();owner=country;epoch=PlanningEpoch();}
    auto &entry=cache[target->id];
    if(entry.dependency.Valid())return entry.isolated;
    PlanningReadScope read(entry.dependency);WatchPlanningRules();PlanningArea(target->id);
    entry.isolated=ComputeIsolatedGroundTarget(country,target);return entry.isolated;
}

bool IsAirCombat(const CArmy *army) {
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    return mutableArmy != nullptr && mutableArmy->IsAirForce() && !mutableArmy->IsTransport();
}

bool IsFighter(const CArmy *army) {
    if (!IsAirCombat(army)) return false;
    std::string name = LowerTypeName(army);
    return name.find("fighter") != std::string::npos ||
           name.find("interceptor") != std::string::npos ||
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"           name.find("步兵") != std::string::npos;
}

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
"######],
        after: r######"           name.find("步兵") != std::string::npos;
}

bool IsHighValue(const CArmy *army) {
    // Expansion reuse requires these unit traits to be independent of cash and remote territory.
    if (army == nullptr || army->basicAbilities == nullptr) return false;
    CArmy *mutableArmy = const_cast<CArmy *>(army);
    if (mutableArmy->HasCard(COMMANDER)) return true;

    if (mutableArmy->IsTransport()) return false;
    if(GroundUnitRole(army->basicAbilities,army->country)>=2)return true;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"            }
    }
    int moneyIncome = std::max(0, PlanningIncome(country, false));
    int industryIncome = std::max(0, PlanningIncome(country, true));
    int moneyDeficit = std::max(0, moneyUpkeep - moneyIncome);
    int industryDeficit = std::max(0, industryUpkeep - industryIncome);
    int moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(moneyDeficit) * (emergency ? 1 : 2)));
    int industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(industryDeficit) * (emergency ? 1 : 2)));
    if (!emergency && ShouldHoardForAmbush(country)) {
        if (price > 0 || moneyUpkeep > 0) {
            moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(moneyReserve) +
                    std::max(50LL, static_cast<long long>(moneyUpkeep) * 2)));
        }
        if (industry > 0 || industryUpkeep > 0) {
            industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(industryReserve) +
                    std::max(25LL, static_cast<long long>(industryUpkeep) * 2)));
        }
"######],
        after: r######"            }
    }
    int moneyIncome = std::max(0, PlanningIncome(country, false));
    int industryIncome = std::max(0, PlanningIncome(country, true));
    int moneyDeficit = std::max(0, moneyUpkeep - moneyIncome);
    int industryDeficit = std::max(0, industryUpkeep - industryIncome);
    int moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(moneyDeficit) * (emergency ? 1 : 2)));
    int industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
            static_cast<long long>(industryDeficit) * (emergency ? 1 : 2)));
    if (!emergency && card->type!=ARMY_TYPE_CARD && ShouldHoardForAmbush(country)) {
        if (price > 0 || moneyUpkeep > 0) {
            moneyReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(moneyReserve) +
                    std::max(50LL, static_cast<long long>(moneyUpkeep) * 2)));
        }
        if (industry > 0 || industryUpkeep > 0) {
            industryReserve = static_cast<int>(std::min<long long>(INT_MAX,
                    static_cast<long long>(industryReserve) +
                    std::max(25LL, static_cast<long long>(industryUpkeep) * 2)));
        }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"        Add(value,std::get<3>(key));Add(value,std::get<4>(key));Add(value,std::get<5>(key));
        Add(value,std::get<6>(key));Add(value,std::get<7>(key));Add(value,std::get<8>(key));
        // Pointer alignment must not cluster the low bits of the flat index.
        value^=value>>16;value*=size_t(0x7feb352d);
        value^=value>>15;value*=size_t(0x846ca68b);value^=value>>16;
        return value;
    }
};
struct CachedBattle {
    PlanningDependency dependency{true};
    BattleEstimate value;
    BattleKey key{};
    size_t hash=0;
    CachedBattle *older=nullptr,*newer=nullptr;
};
// Keep the active volleys and formation alternatives resident together. Evicting
// a combat entry also invalidates its dependent operation forecasts.
constexpr size_t BattleCapacity=32768,BattleIndexSize=131072;
std::unique_ptr<CachedBattle[]> battleEntries;
std::array<unsigned int,BattleIndexSize> battleIndex{};
size_t battleCount=0;
CachedBattle *oldestBattle=nullptr,*newestBattle=nullptr;
std::uint64_t battleEpoch = 0;

void TouchBattle(CachedBattle &battle) {
    if(newestBattle==&battle)return;
    if(battle.older)battle.older->newer=battle.newer;
"######],
        after: r######"        Add(value,std::get<3>(key));Add(value,std::get<4>(key));Add(value,std::get<5>(key));
        Add(value,std::get<6>(key));Add(value,std::get<7>(key));Add(value,std::get<8>(key));
        // Pointer alignment must not cluster the low bits of the flat index.
        value^=value>>16;value*=size_t(0x7feb352d);
        value^=value>>15;value*=size_t(0x846ca68b);value^=value>>16;
        return value;
    }
};
struct CachedBattle {
    PlanningDependency dependency{true};
    CombatForecast value;
    BattleKey key{};
    size_t hash=0;
    CachedBattle *older=nullptr,*newer=nullptr;
};
// Complete forecasts retain live combat-trait dependencies. Pure numeric odds
// are also shared across different units without changing the damage formula.
constexpr size_t BattleCapacity=32768,BattleIndexSize=131072;
std::unique_ptr<CachedBattle[]> battleEntries;
std::array<unsigned int,BattleIndexSize> battleIndex{};
size_t battleCount=0;
CachedBattle *oldestBattle=nullptr,*newestBattle=nullptr;
std::uint64_t battleEpoch = 0;

void TouchBattle(CachedBattle &battle) {
    if(newestBattle==&battle)return;
    if(battle.older)battle.older->newer=battle.newer;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    return static_cast<int>(std::min(100000LL,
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
    if (battleEpoch != PlanningWorldEpoch()) { ResetBattleCache();battleEpoch = PlanningWorldEpoch(); }
    const BattleKey key{source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense};
    auto &cached=ReadBattleCache(key);
    // LLM observations do not open a local planning epoch; always read their live state.
    if (g_planningDepth > 0 && cached.dependency.Valid()) return cached.value;
    PlanningReadScope scope(cached.dependency);
    if(WatchPlanningCombatArmy(army)&&WatchPlanningCombatArmy(defender)) {
        WatchPlanningCombatArea(source->id);WatchPlanningCombatArea(position->id);WatchPlanningCombatArea(target->id);
        if(army->basicAbilities->stackSplashFalloff>0)PlanningArea(target->id);
    } else {
        PlanningArea(source->id);PlanningArea(position->id);PlanningArea(target->id);
    }
    if (army->basicAbilities->mobileRetreat || defender->basicAbilities->mobileRetreat) {
        for (int id : {position->id, target->id}) for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n)
            WatchPlanningMovement(g_Scene.GetAdjacentAreaID(id, n));
    }
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
"######],
        after: r######"    return static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(army->hp, damage)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
}

DamageOdds ArmyDamage(CArmy *army, int extra, int defence, int targetDice, float multiplier, int hp, int targetHp) {
    return PredictDiceDamage(army->basicAbilities->minAttack, army->basicAbilities->maxAttack,
        army->GetNumDices(hp), extra, defence, targetDice, multiplier, targetHp);
}

CombatForecast EstimateCombat(CArea *source, CArmy *army, CArea *target, CArea *position = nullptr,
                              CArmy *defender = nullptr, int attackerHp = -1, int defenderHp = -1,
                              int extraAttack = 0, int extraDefense = 0) {
    CombatForecast result;
    if (position == nullptr) position = source;
    if (!defender) defender = target->GetArmy(0);
    if (defender == nullptr || defender->basicAbilities == nullptr) return result;
    if (attackerHp < 0) attackerHp = army->hp;
    if (defenderHp < 0) defenderHp = defender->hp;
    if (battleEpoch != PlanningWorldEpoch()) { ResetBattleCache();battleEpoch = PlanningWorldEpoch(); }
    const BattleKey key{source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense};
    auto &cached=ReadBattleCache(key);
    // LLM observations do not open a local planning epoch; always read their live state.
    if (g_planningDepth > 0 && cached.dependency.Valid()) return cached.value;
    PlanningReadScope scope(cached.dependency);
    const bool tracked=WatchPlanningCombatTraits(army)&&WatchPlanningCombatTraits(defender);
    if(tracked) {
        WatchPlanningCombatArea(source->id);WatchPlanningCombatArea(position->id);WatchPlanningCombatArea(target->id);
    } else {
        PlanningArea(source->id);PlanningArea(position->id);PlanningArea(target->id);
    }
    if (army->basicAbilities->mobileRetreat || defender->basicAbilities->mobileRetreat) {
        for (int id : {position->id, target->id}) for (int n = 0; n < g_Scene.GetNumAdjacentAreas(id); ++n)
            WatchPlanningMovement(g_Scene.GetAdjacentAreaID(id, n));
    }
    ArmyDef *ability = army->basicAbilities;
    CFight fight;
    if (ability->UsesAirstrikeAttack()) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender)) {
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
"######],
        after: r######"                !CanArmyRetreatFrom(position, army) && !CanArmyRetreatFrom(target, defender)) {
                const auto second = ArmyDamage(defender, counterAttack, defence,
                    army->GetNumDices(std::max(1, attackerHp - result.counter)), counterRate,
                    std::max(1, defenderHp - result.damage), std::max(1, attackerHp - result.counter));
                result.counter = static_cast<int>(std::min(1000000LL, result.counter + static_cast<long long>(second.mean)));
                result.counterRisk = static_cast<int>(std::min(1000000LL, result.counterRisk + static_cast<long long>(second.upper)));
                result.deathChance = std::min(1.0, result.deathChance + second.lethalUpper);
            }
        }
    }
    // Detached recruitment previews have no live identity to invalidate.
    if(!tracked)cached.dependency.Clear();
    cached.value = result;
    return result;
}

BattleEstimate EstimateBattle(CArea *source,CArmy *army,CArea *target,CArea *position=nullptr) {
    if(!position)position=source;
    CArmy *defender=target->GetArmy(0);
    BattleEstimate result;
    static_cast<CombatForecast &>(result)=EstimateCombat(source,army,target,position,defender);
    ArmyDef *ability=army->basicAbilities;
    // Tactical scoring uses actual remaining HP and collateral victims. These
    // values are not inputs to a hypothetical pair's damage distribution.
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"                if (area == source && area->GetArmy(j) == army) continue;
                CArmy *victim = area->GetArmy(j);
                const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, area) /
                    GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                const int value = DamageValue(victim, static_cast<int>(splash * waterRate));
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
        }
    }
    cached.value = result;
    return result;
}

int AreaPower(CArea *area, CArmy *excluded = nullptr) {
    int value = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (army != excluded) value += ArmyPower(army);
    }
    return value;
"######],
        after: r######"                if (area == source && area->GetArmy(j) == army) continue;
                CArmy *victim = area->GetArmy(j);
                const float waterRate = GetArmyWaterAttackMultiplier(ability, victim != nullptr ? victim->basicAbilities : nullptr, area) /
                    GetArmyWaterAttackMultiplier(ability, defender->basicAbilities, target);
                const int value = DamageValue(victim, static_cast<int>(splash * waterRate));
                if (IsEnemy(source->country, area)) result.gain += value;
                else result.loss += value;
            }
        }
    }
    return result;
}

int AreaPower(CArea *area, CArmy *excluded = nullptr) {
    int value = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (army != excluded) value += ArmyPower(army);
    }
    return value;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    return result;
}

int ArmyPower(CArmy *army) {
    if(!army||!army->basicAbilities||army->hp<=0)return 0;
    return ReadArmyValue(g_planningArmyPower,army,ComputeArmyPower);
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
    return EstimateBattle(source, army, target, position, defender, attackerHp, defenderHp, extraAttack, extraDefense);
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
    const int role=ground?(IsRemote(army)?3:(army->basicAbilities->id==TANK||army->basicAbilities->id==HEAVY_TANK||
        army->basicAbilities->retainMovementOnKill)?2:1):0;
    const int safety=static_cast<int>(std::max(0LL,1024-hit.counterRisk*1024LL/std::max(1,army->hp)));
    const int efficiency=static_cast<int>(std::min(4095LL,hit.damage*1024LL/std::max(1,hit.counter+1)));
    return (hit.counterRisk==0?20000000:0)+role*5000000+safety*4096+efficiency;
}

bool CongestedGroundExchange(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit) {
    if(!source||!target||!IsLandCombat(army)||IsRemote(army)||
       army->hp<army->GetMaxStrength()||hit.damage<=0||
       GetAreaOccupiedUnitCount(source)<GetAreaUnitCapacity(source->id))return false;
    // Congestion may waive price efficiency, never turn an ineffective attack
"######],
        after: r######"    return result;
}

int ArmyPower(CArmy *army) {
    if(!army||!army->basicAbilities||army->hp<=0)return 0;
    return ReadArmyValue(g_planningArmyPower,army,ComputeArmyPower);
}

CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp, int extraAttack, int extraDefense) {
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    CArmy *army = source->GetArmy(armyIndex);
    if (army == nullptr || army->IsTransport()) return 0;
    const auto key = std::make_pair(army, position->id);
    auto found = g_firingPositions.find(key);
    if (found != g_firingPositions.end()) return found->second;
    int current = 0;
    for (const auto &attack : AttackOptions(army)) current = std::max(current, attack.second);
    int best = 0;
    for (int targetId : LegalAttackTargets(source, position, armyIndex)) {
        CArea *target = g_Scene.GetArea(targetId);
        BattleEstimate forecast = EstimateBattle(source, army, target, position);
        int score = AttackValue(source, position, army, target, forecast);
        const int ownPower = ArmyPower(army);
        const int survivingPower = static_cast<int>(static_cast<long long>(ownPower) *
                std::max(0, army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposedPower = IncomingPower(source->country, position) - AreaPower(position, army);
        const int addedExposure = std::max(0, exposedPower - survivingPower) -
                                  std::max(0, exposedPower - ownPower);
        score -= std::min(1000, addedExposure);
        best = std::max(best, score);
"######],
        after: r######"    CArmy *army = source->GetArmy(armyIndex);
    if (army == nullptr || army->IsTransport()) return 0;
    const auto key = std::make_pair(army, position->id);
    auto found = g_firingPositions.find(key);
    if (found != g_firingPositions.end()) return found->second;
    int current = 0;
    for (const auto &attack : AttackOptions(army)) current = std::max(current, attack.second);
    int best = 0;
    for (int targetId : LegalAttackTargets(source, position, armyIndex)) {
        CArea *target = g_Scene.GetArea(targetId);
        if(!GroundChaseAllowed(army,target))continue;
        BattleEstimate forecast = EstimateBattle(source, army, target, position);
        int score = AttackValue(source, position, army, target, forecast);
        const int ownPower = ArmyPower(army);
        const int survivingPower = static_cast<int>(static_cast<long long>(ownPower) *
                std::max(0, army->hp - forecast.counter) / std::max(1, army->hp));
        const int exposedPower = IncomingPower(source->country, position) - AreaPower(position, army);
        const int addedExposure = std::max(0, exposedPower - survivingPower) -
                                  std::max(0, exposedPower - ownPower);
        score -= std::min(1000, addedExposure);
        best = std::max(best, score);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r######"    PlanningScope();
    ~PlanningScope();
    PlanningScope(const PlanningScope &) = delete;
    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);
bool CanStageOnAlliedArea(CArea *source, CArea *target, CArmy *army);
bool HasStrategicTargets(CCountry *country);

bool IsRemote(const CArmy *army);
bool IsAirCombat(const CArmy *army);
bool IsFighter(const CArmy *army);
bool IsAttackAircraft(const CArmy *army);
bool IsBomber(const CArmy *army);
bool IsSubmarine(const CArmy *army);
bool IsMachineGun(const CArmy *army);
bool IsMachineGun(const ArmyDef *armyDef);
bool IsInfantry(const CArmy *army);
bool IsHighValue(const CArmy *army);
bool IsLowValue(const CArmy *army);
"######],
        after: r######"    PlanningScope();
    ~PlanningScope();
    PlanningScope(const PlanningScope &) = delete;
    PlanningScope &operator=(const PlanningScope &) = delete;
};
bool CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId);
bool CanStageOnAlliedArea(CArea *source, CArea *target, CArmy *army);
bool HasStrategicTargets(CCountry *country);

bool IsRemote(const CArmy *army);
// 0: non-ground, 1: light occupier, 2: assault, 3: ranged support.
int GroundUnitRole(ArmyDef *ability, CCountry *country);
bool IsIsolatedGroundTarget(CCountry *country, CArea *target);
bool IsAirCombat(const CArmy *army);
bool IsFighter(const CArmy *army);
bool IsAttackAircraft(const CArmy *army);
bool IsBomber(const CArmy *army);
bool IsSubmarine(const CArmy *army);
bool IsMachineGun(const CArmy *army);
bool IsMachineGun(const ArmyDef *armyDef);
bool IsInfantry(const CArmy *army);
bool IsHighValue(const CArmy *army);
bool IsLowValue(const CArmy *army);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"#include "../ArmyTraits.h"
#include "../ConquestScenarioEvents.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
#include "../NativeLog.h"
#include "../../simulation/SimulationRuntime.h"

namespace {
bool tacticalPlanningReady = false;

void LogRemainingMovement(CCountry *country) {
    using namespace AIStrategy;
    int remaining=0,inactive=0,details=0;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||area->country!=country||!area->info.enable)continue;
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||!army->basicAbilities||army->hp<=0||army->movement<=0)continue;
            ++remaining;
            if(!army->active){++inactive;continue;}
            if(details>=16)continue;
            ++details;
            const bool locked=IsConquestScenarioArmyMovementBlocked(army,id);
            const bool recovery=NeedsRecovery(army);
            const int routes=locked?0:static_cast<int>(PlanningReachableMoves(id,index).size());
            int destination=-1,bonus=0;
            const bool assigned=OperationMove(army,destination,bonus);
            WriteNativeLog("AI","remaining movement country=%s round=%d area=%d slot=%d hp=%d maxHp=%d ap=%d locked=%d recovery=%d replenishment=%d reserved=%d departure=%d routes=%d assigned=%d destination=%d",
                country->name,g_GameManager.currentTurnNumMinusOne+1,id,index,army->hp,army->GetMaxStrength(),army->movement,
                locked,recovery,GetAreaRestReplenishment(area,army),GarrisonReserved(army),DefenseAllowsDeparture(area,{army}),
                routes,assigned,destination);
        }
    }
    if(remaining>0)WriteNativeLog("AI","remaining movement summary country=%s round=%d total=%d inactive=%d details=%d reason=no_legal_positive_action",
        country->name,g_GameManager.currentTurnNumMinusOne+1,remaining,inactive,details);
}

struct PreparedMove { int target=-1,value=0; };
PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
    auto compute=[&](bool *reusable) {
        PreparedMove result;
"######],
        after: r######"#include "../ArmyTraits.h"
#include "../ConquestScenarioEvents.h"
#include "../NativeAdjacency.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
#include "../NativeLog.h"
#include "../../simulation/SimulationRuntime.h"

namespace {
bool tacticalPlanningReady = false;
int CombatDamageValue(CArmy *army,int damage);
struct RecoveryReplacement {
    CCountry *country=nullptr;CArmy *army=nullptr;
    int source=-1,target=-1,round=-1;
    std::uint64_t epoch=0;
} recoveryReplacement;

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
        CArea *rear=g_Scene.GetArea(id);if(!rear||rear->country!=position->country||!rear->info.enable)continue;
        for(int index=0;index<rear->armyCount;++index) {
            CArmy *army=rear->GetArmy(index);
            if(!army||!IsLandCombat(army)||IsLowHealth(army,0.85f)||!army->active||
               army->movement<=GetArmyTransitionMovementCost(army,id,position->id)||GarrisonReserved(army)||
               !AreaSupportsArmyKind(position,army)||IsConquestScenarioArmyMovementBlocked(army,id)||
               !DefenseAllowsDeparture(rear,{army}))continue;
            int value=0;
            for(int targetId:PlanningAttackTargets(army->country,army,position)) {
                if(!g_Scene.CheckAttackableFrom(id,position->id,targetId,index))continue;
                CArea *target=g_Scene.GetArea(targetId);CArmy *enemy=target->GetArmy(0);
                const auto hit=ForecastCombat(rear,position,army,target,enemy,army->hp,enemy->hp);
                if(SustainableAttack(army,hit,army->hp))value=std::max(value,CombatDamageValue(enemy,hit.damage)-CombatDamageValue(army,hit.counter));
            }
            if(value<=best)continue;
            std::vector<DefenseUnit> guards;
            for(int i=0;i<position->armyCount;++i)if(position->GetArmy(i)!=wounded)guards.emplace_back(position->GetArmy(i));
            guards.emplace_back(army);
            if(AssessDefense(position,guards,1).fall>0)continue;
            best=value;recoveryReplacement.country=army->country;recoveryReplacement.army=army;
            recoveryReplacement.source=id;recoveryReplacement.target=position->id;
            recoveryReplacement.round=g_GameManager.currentTurnNumMinusOne;
            recoveryReplacement.epoch=PlanningEpoch();
        }
    }
}

void LogRemainingMovement(CCountry *country) {
    using namespace AIStrategy;
    int remaining=0,inactive=0,details=0;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||area->country!=country||!area->info.enable)continue;
        for(int index=0;index<area->armyCount;++index) {
            CArmy *army=area->GetArmy(index);
            if(!army||!army->basicAbilities||army->hp<=0||army->movement<=0)continue;
            ++remaining;
            if(!army->active){++inactive;continue;}
            if(details>=16)continue;
            ++details;
#if defined(REMAKE_AI_DETAILED_IDLE_DIAGNOSTICS)
            const bool locked=IsConquestScenarioArmyMovementBlocked(army,id);
            const bool recovery=NeedsRecovery(army);
            const int routes=locked?0:static_cast<int>(PlanningReachableMoves(id,index).size());
            int destination=-1,bonus=0;
            const bool assigned=OperationMove(army,destination,bonus);
            WriteNativeLog("AI","remaining movement country=%s round=%d area=%d slot=%d hp=%d maxHp=%d ap=%d locked=%d recovery=%d replenishment=%d reserved=%d departure=%d routes=%d assigned=%d destination=%d",
                country->name,g_GameManager.currentTurnNumMinusOne+1,id,index,army->hp,army->GetMaxStrength(),army->movement,
                locked,recovery,GetAreaRestReplenishment(area,army),GarrisonReserved(army),DefenseAllowsDeparture(area,{army}),
                routes,assigned,destination);
#endif
        }
    }
    if(remaining>0)WriteNativeLog("AI","remaining movement summary country=%s round=%d total=%d inactive=%d details=%d reason=no_legal_positive_action",
        country->name,g_GameManager.currentTurnNumMinusOne+1,remaining,inactive,details);
}

struct PreparedMove { int target=-1,value=0; };
PreparedMove BestPlannedMove(CArea *source,CArmy *army,int index) {
    auto compute=[&](bool *reusable) {
        PreparedMove result;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"                       (candidate.recovery<recovery || (candidate.recovery==recovery&&candidate.cost>=bestCost))))continue;
                    least=damage;recovery=candidate.recovery;bestCost=candidate.cost;destination=target->id;screen=nullptr;
                }
            }
            // Trapped troops may still fight their way out instead of waiting
            // for a lethal attack that their available recovery cannot offset.
            if(destination==id&&!screen&&(recovery<=0||least>=army->hp||least>recovery+CombatRecovery(army)))continue;
            action={};action.cardId=INVALID_CARD;action.startAreaId=id;action.targetAreaId=destination;action.x1888=0;
            action.actionType=screen?ActionNode::MOVE_FRONT_NODE:ActionNode::MOVE_NODE;
            action.armyIndex=screen?source->GetArmyIdx(screen):index;
            return true;
        }
    }
    return false;
}

bool ChooseRangedSafetyAction(CCountry *country,AIStrategy::RangedSafety &safety,ActionNode &action) {
    using namespace AIStrategy;
    for(int id:country->areaIdList) {
        CArea *source=g_Scene.GetArea(id);
"######],
        after: r######"                       (candidate.recovery<recovery || (candidate.recovery==recovery&&candidate.cost>=bestCost))))continue;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"    }
}

struct ActionNode *CActionAI::setCpuDriverbyId(int countryIndex, int CGameManagerx38) {
    MAP_TIMING_SCOPE("ai-plan");
    DiplomacyQueryScope diplomacyQueries;
    AIStrategy::PlanningScope planningQueries;

    this->action = false;
    tacticalPlanningReady = false;
    CActionAssist::Instance()->actionToNextAreaTargetIdList.clear();
    this->setActionNodeClear();

    CCountry *curCountry = g_GameManager.GetCountryByIndex(countryIndex);
    this->currentCountry = curCountry;
    if (curCountry == nullptr || curCountry->IsConquested()) {

        CActionAssist::Instance()->actionNode.actionType = ActionNode::INV_NODE;
        return nullptr;
    } else {
"######],
        after: r######"    }
}

struct ActionNode *CActionAI::setCpuDriverbyId(int countryIndex, int CGameManagerx38) {
    MAP_TIMING_SCOPE("ai-plan");
    DiplomacyQueryScope diplomacyQueries;
    AIStrategy::PlanningScope planningQueries;

    this->action = false;
    tacticalPlanningReady = false;
    AIStrategy::ResetGarrisonDeparture();
    CActionAssist::Instance()->actionToNextAreaTargetIdList.clear();
    this->setActionNodeClear();

    CCountry *curCountry = g_GameManager.GetCountryByIndex(countryIndex);
    this->currentCountry = curCountry;
    if (curCountry == nullptr || curCountry->IsConquested()) {

        CActionAssist::Instance()->actionNode.actionType = ActionNode::INV_NODE;
        return nullptr;
    } else {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"            this->turnBeginMoneyQuarter = this->currentCountry->money / 4;
            this->turnBeginIndustryQuarter = this->currentCountry->industry / 4;
            this->turnBeginActiveAreaCount = 0;
        }

        this->getAiPercent(countryIndex);

        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);
        auto &screening=AIStrategy::BeginSafetyPlanning(curCountry);
        AIStrategy::BeginCampaign(curCountry);
        // Attacks move their own actor to the front. Restore defensive screens
        // at the existing end-of-actions stage instead of undoing each shot.
        if (AIStrategy::HasDefenseEmergency(curCountry)) {
            AIStrategy::BeginActionPlanning(curCountry);
            tacticalPlanningReady = true;
            if(AIStrategy::ChooseGarrisonRelief(curCountry,CActionAssist::Instance()->actionNode)) {
                this->action=true;return &CActionAssist::Instance()->actionNode;
            }
            int source=-1, index=-1, target=-1;
"######],
        after: r######"            this->turnBeginMoneyQuarter = this->currentCountry->money / 4;
            this->turnBeginIndustryQuarter = this->currentCountry->industry / 4;
            this->turnBeginActiveAreaCount = 0;
        }

        this->getAiPercent(countryIndex);

        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);
        auto &screening=AIStrategy::BeginSafetyPlanning(curCountry);
        if(ChooseRecoveryReplacement(curCountry,CActionAssist::Instance()->actionNode)) {
            this->action=true;return &CActionAssist::Instance()->actionNode;
        }
        AIStrategy::BeginCampaign(curCountry);
        // Attacks move their own actor to the front. Restore defensive screens
        // at the existing end-of-actions stage instead of undoing each shot.
        if (AIStrategy::HasDefenseEmergency(curCountry)) {
            AIStrategy::BeginActionPlanning(curCountry);
            tacticalPlanningReady = true;
            if(AIStrategy::ChooseGarrisonRelief(curCountry,CActionAssist::Instance()->actionNode)) {
                this->action=true;return &CActionAssist::Instance()->actionNode;
            }
            int source=-1, index=-1, target=-1;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"void CActionAI::moveAndAttack() {
    MAP_TIMING_SCOPE("ai-move");
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    if (!tacticalPlanningReady) AIStrategy::BeginActionPlanning(country);
    tacticalPlanningReady = true;
    if(AIStrategy::ChooseGarrisonRelief(country,CActionAssist::Instance()->actionNode)) {
        this->action=true;return;
    }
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
"######],
        after: r######"void CActionAI::moveAndAttack() {
    MAP_TIMING_SCOPE("ai-move");
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    if (!tacticalPlanningReady) AIStrategy::BeginActionPlanning(country);
    tacticalPlanningReady = true;
    if(AIStrategy::ChooseGarrisonRelief(country,CActionAssist::Instance()->actionNode)) {
        this->action=true;return;
    }
    static MapTimingStats moveChoiceTiming;
    ActiveMapTimingScope moveChoiceScope("ai-move-choice",moveChoiceTiming);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    }
    return Army->movement > 0;
}

bool AIStrategy::CanStageOnAlliedArea(CArea *source,CArea *target,CArmy *army) {
    if(!source||!target||!army||!army->basicAbilities||!source->info.enable||source->info.sea||
       !target->info.enable||target->info.sea||!army->basicAbilities->canOccupy||army->IsNavy()||army->IsTransport())return false;
    CCountry *country=army->country?army->country:source->country;
    if(!IsDiplomacyAiControlled(country)||target->country==country||!AreDiplomaticAllies(country,target->country)||
       target->armyCount>0||target->armyDrafting||target->armyMovingIn||target->armyMovingToFront||
       !target->CanContainArmy(army)||IsConquestScenarioArmyMovementBlocked(army,source->id)||
       IsConquestScenarioArmyMovementBlocked(army,target->id))return false;
    const int count=g_Scene.GetNumAreas(),speed=std::max(0,army->basicAbilities->movement);
    if(speed<=0||source->id<0||target->id<0||source->id>=count||target->id>=count)return false;
    struct Flow { PlanningDependency dependency{true}; std::vector<int> distance; };
    using Key=std::tuple<CCountry *,bool,int>;
    static std::map<Key,Flow> flows;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningWorldEpoch()){flows.clear();epoch=PlanningWorldEpoch();}
    const bool crossCountry=army->basicAbilities->crossCountry;
    const Key key(country,crossCountry,speed);
"######],
        after: r######"    }
    return Army->movement > 0;
}

bool AIStrategy::CanStageOnAlliedArea(CArea *source,CArea *target,CArmy *army) {
    if(!source||!target||!army||!army->basicAbilities||!source->info.enable||source->info.sea||
       !target->info.enable||target->info.sea||!army->basicAbilities->canOccupy||army->IsNavy()||army->IsTransport())return false;
    CCountry *country=army->country?army->country:source->country;
    if(!IsDiplomacyAiControlled(country)||target->country==country||!AreDiplomaticAllies(country,target->country)||
       target->armyCount>0||target->armyDrafting||target->armyMovingIn||target->armyMovingToFront||
       !PlanningCanContainArmy(target,army)||IsConquestScenarioArmyMovementBlocked(army,source->id)||
       IsConquestScenarioArmyMovementBlocked(army,target->id))return false;
    const int count=g_Scene.GetNumAreas(),speed=std::max(0,army->basicAbilities->movement);
    if(speed<=0||source->id<0||target->id<0||source->id>=count||target->id>=count)return false;
    struct Flow { PlanningDependency dependency{true}; std::vector<int> distance; };
    using Key=std::tuple<CCountry *,bool,int>;
    static std::map<Key,Flow> flows;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningWorldEpoch()){flows.clear();epoch=PlanningWorldEpoch();}
    const bool crossCountry=army->basicAbilities->crossCountry;
    const Key key(country,crossCountry,speed);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    const bool alliedStaging=CanStageOnAlliedArea(source,targetArea,army);
    if (diplomacy) {
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled)&&!alliedStaging) {
            return false;
        }
    } else if (source->country->ai && CActionAssist::Instance()->getAlliance(sourceId,target,ALLY) &&
               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea&&!alliedStaging) {
        return false;
    }
    if(aiTransport&&!targetArea->info.sea&&targetArea->country!=attacker)return false;
    return future?PlanningCanContainArmy(targetArea,army):targetArea->CanContainArmy(army);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost,bool transit) {
    if(reader)reader->WatchTransit(from,attacker);
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
        if(!seaBudgetReady) {
            ArmyDef *transport=CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,attacker->name);
            seaBudget=transport?transport->movement:1;seaBudgetReady=true;
"######],
        after: r######"    const bool alliedStaging=CanStageOnAlliedArea(source,targetArea,army);
    if (diplomacy) {
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled)&&!alliedStaging) {
            return false;
        }
    } else if (source->country->ai && CActionAssist::Instance()->getAlliance(sourceId,target,ALLY) &&
               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea&&!alliedStaging) {
        return false;
    }
    if(aiTransport&&!targetArea->info.sea&&targetArea->country!=attacker)return false;
    // Current-turn reach is cached too: friendly arrivals/departures change
    // capacity without changing transit ownership. Both searches observe it.
    return PlanningCanContainArmy(targetArea,army);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost,bool transit) {
    if(reader)reader->WatchTransit(from,attacker);
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
        if(!seaBudgetReady) {
            ArmyDef *transport=CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,attacker->name);
            seaBudget=transport?transport->movement:1;seaBudgetReady=true;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"

#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../ai/AIStrategy.h"

int GetAreaOccupiedUnitCount(const CArea *area) {
    if (area == nullptr) return 0;
    int count = area->armyCount;
    CArmy *pending[] = {area->armyDrafting, area->armyMovingIn, area->armyMovingToFront};
    for (int i = 0; i < 3; ++i) {
        if (pending[i] == nullptr) continue;
        bool counted = false;
        for (int j = 0; j < area->armyCount; ++j) counted |= area->army[j] == pending[i];
        for (int j = 0; j < i; ++j) counted |= pending[j] == pending[i];
"######],
        after: r######"

#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../ai/AIStrategy.h"
#include "../ai/AICardPlanning.h"

int GetAreaOccupiedUnitCount(const CArea *area) {
    if (area == nullptr) return 0;
    int count = area->armyCount;
    CArmy *pending[] = {area->armyDrafting, area->armyMovingIn, area->armyMovingToFront};
    for (int i = 0; i < 3; ++i) {
        if (pending[i] == nullptr) continue;
        bool counted = false;
        for (int j = 0; j < area->armyCount; ++j) counted |= area->army[j] == pending[i];
        for (int j = 0; j < i; ++j) counted |= pending[j] == pending[i];
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"        movePath.back() != targetArea->id) {
        WriteNativeLog("Movement", "movement rejected without valid path start=%d target=%d",
                       this->id, targetArea->id);
        return;
    }
    if (targetArea->country != nullptr) {
        commander = targetArea->country->GetCommanderName();
    }
    int moveCost = GetAreaPathMovementCost(movePath, pArmy);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;
    const bool alliedStaging=AIStrategy::CanStageOnAlliedArea(this,targetArea,pArmy);

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
        std::vector<CArea *> pathCaptureAreas;
        if (movingCountry != nullptr && movePath.size() > 2) {
            for (int i = 1; i < (int)movePath.size() - 1; i++) {
                CArea *pathArea = g_Scene.GetArea(movePath[i]);
                if (pathArea == nullptr || !pathArea->info.enable || pathArea->armyCount > 0 || !pathArea->CanContainArmy(pArmy))
                    continue;
                if (pathArea->country == movingCountry)
"######],
        after: r######"        movePath.back() != targetArea->id) {
        WriteNativeLog("Movement", "movement rejected without valid path start=%d target=%d",
                       this->id, targetArea->id);
        return;
    }
    if (targetArea->country != nullptr) {
        commander = targetArea->country->GetCommanderName();
    }
    int moveCost = GetAreaPathMovementCost(movePath, pArmy);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;
    if(!AIStrategy::ValidateGarrisonDeparture(this,targetArea,pArmy))return;
    const bool alliedStaging=AIStrategy::CanStageOnAlliedArea(this,targetArea,pArmy);

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
        std::vector<CArea *> pathCaptureAreas;
        if (movingCountry != nullptr && movePath.size() > 2) {
            for (int i = 1; i < (int)movePath.size() - 1; i++) {
                CArea *pathArea = g_Scene.GetArea(movePath[i]);
                if (pathArea == nullptr || !pathArea->info.enable || pathArea->armyCount > 0 || !pathArea->CanContainArmy(pArmy))
                    continue;
                if (pathArea->country == movingCountry)
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"            movingCountry->AddArea(targetArea->id);

            g_Scene.SetAreaCountry(targetArea->id, movingCountry);

            if (!targetArea->info.sea && targetCountry != nullptr && targetCountry->IsConquested() ) {
                targetCountry->BeConquestedBy(movingCountry);
            }
        }

        this->RemoveArmy(pArmy);
        targetArea->SetMoveInArmy(this, pArmy, willOccupy, willComplain, commander);

        if (targetArea->info.sea && !this->info.sea && !pArmy->IsNavy() &&
            !pArmy->basicAbilities->CanSailWithoutTransport()) {
            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, pArmy->country != nullptr ? pArmy->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
            pArmy->movement = std::min(pArmy->movement, transportMovement);
        }
        pArmy->movement = std::max(0, pArmy->movement - moveCost);
        EnforceConquestScenarioArmyMovementLock(pArmy, targetArea->id);

        if (this->armyCount == 0) {

            g_Scene.AdjacentAreasEncirclement(this->id);
        }

    }
}

void CArea::SetMoveInArmy(struct CArea *origin, struct CArmy *armyIn, bool willOccupy,
                          bool willComplain, const char *complainCommander) {
    if (origin == nullptr || armyIn == nullptr) {
"######],
        after: r######"            movingCountry->AddArea(targetArea->id);

            g_Scene.SetAreaCountry(targetArea->id, movingCountry);

            if (!targetArea->info.sea && targetCountry != nullptr && targetCountry->IsConquested() ) {
                targetCountry->BeConquestedBy(movingCountry);
            }
        }

        this->RemoveArmy(pArmy);
        if(!AIStrategy::CompleteGarrisonDeparture(this,targetArea,pArmy))return;
        targetArea->SetMoveInArmy(this, pArmy, willOccupy, willComplain, commander);

        if (targetArea->info.sea && !this->info.sea && !pArmy->IsNavy() &&
            !pArmy->basicAbilities->CanSailWithoutTransport()) {
            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, pArmy->country != nullptr ? pArmy->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
            pArmy->movement = std::min(pArmy->movement, transportMovement);
        }
        pArmy->movement = std::max(0, pArmy->movement - moveCost);
        EnforceConquestScenarioArmyMovementLock(pArmy, targetArea->id);

        if (this->armyCount == 0 && this->armyDrafting == nullptr) {

            g_Scene.AdjacentAreasEncirclement(this->id);
        }

    }
}

void CArea::SetMoveInArmy(struct CArea *origin, struct CArmy *armyIn, bool willOccupy,
                          bool willComplain, const char *complainCommander) {
    if (origin == nullptr || armyIn == nullptr) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp",
        before: &[r######"    }
}

bool CCountry::IsCardUnlock(struct CardDef *card) {
    if (card == nullptr) {
        return false;
    }
    return card->tech <= this->tech;
}

bool CCountry::CheckCardTargetArea(CardDef *cardDef, int areaId) {
    if (cardDef == nullptr) {
        return false;
    }
    if (IsConquestScenarioCardUseRestricted(this, cardDef)) {
        return false;
    }
    CArea *area = g_Scene.GetArea(areaId);
    if (area == nullptr) return false;

"######],
        after: r######"    }
}

bool CCountry::IsCardUnlock(struct CardDef *card) {
    if (card == nullptr) {
        return false;
    }
    return card->tech <= this->tech;
}

bool CanRecruitGroundArmyReplacing(CCountry *country,CardDef *card,CArea *area,CArmy *leaving) {
    if(!country||!card||card->type!=ARMY_TYPE_CARD||!area||!area->info.enable||area->info.sea||
       area->country!=country||area->armyDrafting||!country->IsCardUnlock(card)||
       IsRuntimeCardDisabled(card->id,country->name)||IsConquestScenarioCardUseRestricted(country,card)||
       !CanAffordGameplayCard(country,card))return false;
    if(leaving&&(area->GetArmyIdx(leaving)<0||leaving->country!=country||area->armyMovingIn||area->armyMovingToFront))return false;
    if(GetAreaOccupiedUnitCount(area)-(leaving?1:0)>=GetAreaUnitCapacity(area->id))return false;
    return country->CountryTroopSummonConditionCheck(card,area->id);
}

bool CCountry::CheckCardTargetArea(CardDef *cardDef, int areaId) {
    if (cardDef == nullptr) {
        return false;
    }
    if (IsConquestScenarioCardUseRestricted(this, cardDef)) {
        return false;
    }
    CArea *area = g_Scene.GetArea(areaId);
    if (area == nullptr) return false;

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp",
        before: &[r######"
            if (area->country == this && area->armyCount > 0) {
                CArmy *armyTop = area->GetArmy(0);
                return armyTop != nullptr && armyTop->level < 4;
            }
        }
        return false;
    }

    if (cardDef->type == ARMY_TYPE_CARD) {
        if (area->armyDrafting != nullptr || !AreaHasUnitSpace(area)) {
            return false;
        }
        if (area->info.sea) {
            return false;
        }
        if (area->country != this) {
            return false;
        }
        return this->CountryTroopSummonConditionCheck(cardDef, areaId);
    }

    return false;
}

bool CCountry::CheckCardTargetArmy(CardDef *cardDef, int AreaID, int ArmyIndex) {
    if (cardDef == nullptr) {
        return false;
    }
    CArea *pArea = g_Scene.GetArea(AreaID);
"######],
        after: r######"
            if (area->country == this && area->armyCount > 0) {
                CArmy *armyTop = area->GetArmy(0);
                return armyTop != nullptr && armyTop->level < 4;
            }
        }
        return false;
    }

    if (cardDef->type == ARMY_TYPE_CARD) {
        return CanRecruitGroundArmyReplacing(this,cardDef,area,nullptr);
    }

    return false;
}

bool CCountry::CheckCardTargetArmy(CardDef *cardDef, int AreaID, int ArmyIndex) {
    if (cardDef == nullptr) {
        return false;
    }
    CArea *pArea = g_Scene.GetArea(AreaID);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CardAvailability.h",
        before: &[r######"#pragma once
#include <string>
class TiXmlElement;
void ClearRuntimeCardAvailability();
void ReadRuntimeCardAvailability(int id, const TiXmlElement *card);
bool IsRuntimeCardDisabled(int id, const std::string &country);
"######],
        after: r######"#pragma once
#include <string>
class TiXmlElement;
struct CCountry;
struct CArea;
struct CArmy;
struct CardDef;
void ClearRuntimeCardAvailability();
void ReadRuntimeCardAvailability(int id, const TiXmlElement *card);
bool IsRuntimeCardDisabled(int id, const std::string &country);
bool CanRecruitGroundArmyReplacing(CCountry *country, CardDef *card, CArea *area, CArmy *leaving);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapPerformance.h",
        before: &[r######"        stats.count = 0;
        stats.totalMs = stats.maximumMs = 0;
        stats.reported = now;
    }
private:
    const char *label;
    MapTimingStats &stats;
    std::chrono::steady_clock::time_point started;
};

#define MAP_TIMING_SCOPE(label) \
    static MapTimingStats mapTimingStats; \
    MapTimingScope mapTimingScope(label, mapTimingStats)

#endif
"######],
        after: r######"        stats.count = 0;
        stats.totalMs = stats.maximumMs = 0;
        stats.reported = now;
    }
private:
    const char *label;
    MapTimingStats &stats;
    std::chrono::steady_clock::time_point started;
};

class DisabledMapTimingScope {
public:
    DisabledMapTimingScope(const char *, MapTimingStats &) {}
};
#if defined(REMAKE_DISABLE_STAGE_TIMING)
using ActiveMapTimingScope = DisabledMapTimingScope;
#else
using ActiveMapTimingScope = MapTimingScope;
#endif

#define MAP_TIMING_SCOPE(label) \
    static MapTimingStats mapTimingStats; \
    ActiveMapTimingScope mapTimingScope(label, mapTimingStats)

#endif
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/SoundMuteOverrides.cpp",
        before: &[r######"#undef _ZN10CCSoundBox6PlaySEEPKc
#undef _ZN10CCSoundBox6LoadSEEPKc
#undef _ZN10CCSoundBox9StopAllSEEv

extern "C" void easytech_ZN9CSoundRes10PlayCharSEE10SND_EFFECT(CSoundRes *, SND_EFFECT);
extern "C" void easytech_ZN10CCSoundBox6PlaySEEPKc(CCSoundBox *, const char *);
extern "C" void easytech_ZN10CCSoundBox6LoadSEEPKc(CCSoundBox *, const char *);
extern "C" void easytech_ZN10CCSoundBox9StopAllSEEv(CCSoundBox *);

extern "C" void _ZN9CSoundRes10PlayCharSEE10SND_EFFECT(CSoundRes *self, SND_EFFECT effect) {
    easytech_ZN9CSoundRes10PlayCharSEE10SND_EFFECT(self, effect);
}

extern "C" void _ZN10CCSoundBox6PlaySEEPKc(CCSoundBox *self, const char *name) {
    easytech_ZN10CCSoundBox6PlaySEEPKc(self, name);
}

extern "C" void _ZN10CCSoundBox6LoadSEEPKc(CCSoundBox *self, const char *name) {
    easytech_ZN10CCSoundBox6LoadSEEPKc(self, name);
}

extern "C" void _ZN10CCSoundBox9StopAllSEEv(CCSoundBox *self) {
    easytech_ZN10CCSoundBox9StopAllSEEv(self);
}
"######],
        after: r######"#undef _ZN10CCSoundBox6PlaySEEPKc
#undef _ZN10CCSoundBox6LoadSEEPKc
#undef _ZN10CCSoundBox9StopAllSEEv

extern "C" void easytech_ZN9CSoundRes10PlayCharSEE10SND_EFFECT(CSoundRes *, SND_EFFECT);
extern "C" void easytech_ZN10CCSoundBox6PlaySEEPKc(CCSoundBox *, const char *);
extern "C" void easytech_ZN10CCSoundBox6LoadSEEPKc(CCSoundBox *, const char *);
extern "C" void easytech_ZN10CCSoundBox9StopAllSEEv(CCSoundBox *);

extern "C" void _ZN9CSoundRes10PlayCharSEE10SND_EFFECT(CSoundRes *self, SND_EFFECT effect) {
    if(ShouldMuteGameSE())return;
    easytech_ZN9CSoundRes10PlayCharSEE10SND_EFFECT(self, effect);
}

extern "C" void _ZN10CCSoundBox6PlaySEEPKc(CCSoundBox *self, const char *name) {
    // Bound engine calls reach this path even when the source-side helper is
    // muted. Do not allocate hundreds of inaudible tracks during fast AI turns.
    if(ShouldMuteGameSE())return;
    easytech_ZN10CCSoundBox6PlaySEEPKc(self, name);
}

extern "C" void _ZN10CCSoundBox6LoadSEEPKc(CCSoundBox *self, const char *name) {
    easytech_ZN10CCSoundBox6LoadSEEPKc(self, name);
}

extern "C" void _ZN10CCSoundBox9StopAllSEEv(CCSoundBox *self) {
    easytech_ZN10CCSoundBox9StopAllSEEv(self);
}
"######,
    },
];
