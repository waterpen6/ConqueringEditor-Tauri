use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r######"        code/ai/AIStrategy.cpp
        code/ai/AIPlanningCache.cpp
        code/ai/AICombatOdds.cpp
        code/ai/AICardPlanning.cpp
        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIGoals.cpp
        code/ai/AIRangedSafety.cpp
        code/ai/AIPlanSave.cpp
        code/ai/AICampaign.cpp
        code/ai/AICampaignGoals.cpp
        code/ai/AICampaignSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
        code/ai/CActionAssistTools.cpp
        code/basicElements/CArmy.cpp
        code/basicElements/GameUseCard.cpp
        code/basicElements/AreaArmy.cpp
        code/basicElements/ArmyDefs.cpp
        code/ArmyTraits.cpp
"######],
        after: r######"        code/ai/AIStrategy.cpp
        code/ai/AIPlanningCache.cpp
        code/ai/AICombatOdds.cpp
        code/ai/AICardPlanning.cpp
        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIGoals.cpp
        code/ai/AIRangedSafety.cpp
        code/ai/AIPlanSave.cpp
        code/ai/AICampaign.cpp
        code/ai/AIGroundDoctrine.cpp
        code/ai/AICampaignGoals.cpp
        code/ai/AICampaignSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
        code/ai/CActionAssistTools.cpp
        code/basicElements/CArmy.cpp
        code/basicElements/GameUseCard.cpp
        code/basicElements/AreaArmy.cpp
        code/basicElements/ArmyDefs.cpp
        code/ArmyTraits.cpp
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r######"endif()

set_target_properties(modlibeasytech PROPERTIES CXX_VISIBILITY_PRESET protected)

option(REMAKE_OPTIMIZE_GAME_RUNTIME "Optimize playable Debug APK native code" ON)
if(REMAKE_OPTIMIZE_GAME_RUNTIME AND CMAKE_BUILD_TYPE STREQUAL "Debug")
    target_compile_options(modlibeasytech PRIVATE -O2 -fno-strict-aliasing)
endif()
target_compile_options(modlibeasytech PRIVATE -fno-strict-aliasing)

set_property(TARGET modlibeasytech APPEND_STRING PROPERTY LINK_FLAGS
        " -Wl,-z,max-page-size=16384 -Wl,-z,common-page-size=16384")

if(REMAKE_JNI_STAGE_ROOT)
    set(REMAKE_STAGED_LIBRARY
            "${REMAKE_JNI_STAGE_ROOT}/${REMAKE_BUILD_VARIANT}/${ANDROID_ABI}/libmodlibeasytech.so")

    add_custom_command(TARGET modlibeasytech POST_BUILD
            COMMAND ${CMAKE_COMMAND} -E make_directory
                    "${REMAKE_JNI_STAGE_ROOT}/${REMAKE_BUILD_VARIANT}/${ANDROID_ABI}"
"######],
        after: r######"endif()

set_target_properties(modlibeasytech PROPERTIES CXX_VISIBILITY_PRESET protected)

option(REMAKE_OPTIMIZE_GAME_RUNTIME "Optimize playable Debug APK native code" ON)
if(REMAKE_OPTIMIZE_GAME_RUNTIME AND CMAKE_BUILD_TYPE STREQUAL "Debug")
    target_compile_options(modlibeasytech PRIVATE -O2 -fno-strict-aliasing)
endif()
target_compile_options(modlibeasytech PRIVATE -fno-strict-aliasing)

# Preserve IEEE arithmetic and the complete search; optimize the native planner's
# inner loops even when the Android package uses the playable Debug variant.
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.cpp",
        before: &[r######"        if(!PlanningArmies().count(it->first)||it->first->country!=country) { auto old=it++;EraseRoad(old); } else ++it;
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
"######],
        after: r######"        if(!PlanningArmies().count(it->first)||it->first->country!=country) { auto old=it++;EraseRoad(old); } else ++it;
    }
    auto goals=CollectCampaignGoals(country);
    auto existing=std::find_if(goals.begin(),goals.end(),[&](const CampaignGoal &g){return g.id==plan.goal;});
    bool invalid=existing==goals.end() || (existing!=goals.end()&&CampaignGoalDone(country,*existing));
    if(existing!=goals.end()&&CampaignGoalDone(country,*existing)&&plan.phase!=CampaignPhase::Complete){plan.phase=CampaignPhase::Complete;Log(plan,"goal_completed");}
    Choice chosen;
    if(!invalid)chosen=Evaluate(country,*existing,units);
    if(newRound||invalid||plan.stalls>=2) {
        Choice best=chosen;
        auto priority=[](const Choice &choice) {
            return choice.time==Unreachable?0:GroundEnemyPriority(g_GameManager.FindCountry(choice.goal.enemy.c_str()));
        };
        for(const auto &goal:goals) {
            auto candidate=Evaluate(country,goal,units);
            if(priority(candidate)>priority(best)||(priority(candidate)==priority(best)&&candidate.time<best.time))best=std::move(candidate);
        }
        // Switching must pay for another concentration of forces; tactical opportunities cannot steal the army.
        if(invalid||chosen.time==Unreachable||priority(best)>priority(chosen)||best.time+200<chosen.time||plan.stalls>=3)chosen=std::move(best);
    }
    if(chosen.time==Unreachable) {
        // Out-of-horizon targets are not declared impossible; ordinary legal local actions remain available.
        plan.assignments.clear();plan.reserveMoney=plan.reserveIndustry=0;plan.production=-1;plan.reviewed=Round();activeGoal=CampaignGoal{};return;
    }
    if(plan.goal!=chosen.goal.id) {
        const std::string extensions=plan.extensions;
        auto ground=std::move(plan.ground);
        plan=CampaignState{};plan.ground=std::move(ground);plan.extensions=extensions;plan.goal=chosen.goal.id;plan.enemy=chosen.goal.enemy;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaign.h",
        before: &[r######"#pragma once
#include <array>
#include <map>
#include <string>
#include <vector>

struct CCountry;
struct CArmy;
struct CArea;
struct CardDef;
struct ArmyDef;
struct ecFile;
namespace GameSave { struct Core; }

namespace AIStrategy {
enum class CampaignPhase { Approach, Assemble, Breakthrough, Exploit, Hold, Complete };
enum class CampaignRole { Capture, Fire, Screen };
struct CampaignGoal {
    std::string id, enemy;
    std::vector<int> areas, holdAreas;
    std::vector<std::string> armies;
    std::map<std::string, int> resources;
    int earliest = 0, deadline = 0;
    bool hold = false, deny = false;
};
struct CampaignAssignment {
    int target = -1, arrival = 0;
    CampaignRole role = CampaignRole::Capture;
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
    int required = 0, assigned = 0, production = -1, reserveMoney = 0, reserveIndustry = 0;
    std::vector<int> objectives;
    std::map<std::string, CampaignAssignment> assignments;
};
using LongCampaigns = std::map<std::string, CampaignState>;
extern LongCampaigns longCampaigns;
std::vector<CampaignGoal> CollectCampaignGoals(CCountry *country);
std::vector<int> CampaignGoalTargets(CCountry *country, const CampaignGoal &goal);
bool CampaignGoalDone(CCountry *country, const CampaignGoal &goal);
void BeginCampaign(CCountry *country);
void ResetLongCampaigns();
void CampaignActionSettled(CCountry *country);
bool CampaignAllows(CArmy *army, int target);
bool CampaignAllowsAllAt(int target);
int CampaignTargetBonus(CArmy *army, int target);
bool CampaignMove(CArmy *army, int &target, int &bonus);
"######],
        after: r######"#pragma once
#include <array>
#include <map>
#include <string>
#include <vector>
#include <set>

struct CCountry;
struct CArmy;
struct CArea;
struct CardDef;
struct ArmyDef;
struct ecFile;
class TiXmlElement;
struct CountryAction;
namespace GameSave { struct Core; }

namespace AIStrategy {
enum class CampaignPhase { Approach, Assemble, Breakthrough, Exploit, Hold, Complete };
enum class CampaignRole { Capture, Fire, Screen };
struct CampaignGoal {
    std::string id, enemy;
    std::vector<int> areas, holdAreas;
    std::vector<std::string> armies;
    std::map<std::string, int> resources;
    int earliest = 0, deadline = 0;
    bool hold = false, deny = false;
};
struct CampaignAssignment {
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
    int required = 0, assigned = 0, production = -1, reserveMoney = 0, reserveIndustry = 0;
    std::vector<int> objectives;
    std::map<std::string, CampaignAssignment> assignments;
    GroundMemory ground;
};
using LongCampaigns = std::map<std::string, CampaignState>;
extern LongCampaigns longCampaigns;
void CaptureGroundOrigins();
void ObserveGroundEconomy();
void RefreshGroundPriorities(CCountry *country);
int GroundAreaPriority(CCountry *country,CArea *area);
int GroundEnemyPriority(CCountry *enemy);
void GroundActionSettled(CCountry *country,const CountryAction &action,bool progressed);
void GroundActionStarted(CCountry *country,const CountryAction &action);
bool GroundFoughtHere(CCountry *country,int area);
bool GroundAirAvailable(CCountry *country);
void WriteGroundMemory(TiXmlElement *country,const GroundMemory &memory);
bool ReadGroundMemory(TiXmlElement *country,GroundMemory &memory,const std::set<int> &areas,int round);
std::vector<CampaignGoal> CollectCampaignGoals(CCountry *country);
std::vector<int> CampaignGoalTargets(CCountry *country, const CampaignGoal &goal);
bool CampaignGoalDone(CCountry *country, const CampaignGoal &goal);
void BeginCampaign(CCountry *country);
void ResetLongCampaigns();
void CampaignActionSettled(CCountry *country);
bool CampaignAllows(CArmy *army, int target);
bool CampaignAllowsAllAt(int target);
int CampaignTargetBonus(CArmy *army, int target);
bool CampaignMove(CArmy *army, int &target, int &bonus);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaignSave.cpp",
        before: &[r######"bool Invalid(){WriteNativeLog("SaveGame","long campaign extension invalid; original retained");return false;}
void Remove(TiXmlElement *e,const char *name){while(auto child=e->FirstChildElement(name))e->RemoveChild(child);}
}

bool WriteLongCampaigns(ecFile *file){
    if(longCampaigns.empty())return true;
    TiXmlDocument doc;auto root=new TiXmlElement("campaigns");doc.LinkEndChild(root);
    root->SetAttribute("version",1);root->SetAttribute("map",g_GameManager.mapId);
    root->SetAttribute("round",g_GameManager.currentTurnNumMinusOne+1);root->SetAttribute("scenario",g_GameManager.battleFileName);
    for(const auto &entry:longCampaigns){
        CCountry *country=g_GameManager.FindCountry(entry.first.c_str());if(!country||country->defeated||entry.second.goal.empty())continue;
        const auto &p=entry.second;
        TiXmlDocument prior;if(!p.extensions.empty())prior.Parse(p.extensions.c_str(),nullptr,TIXML_ENCODING_UTF8);
        auto old=prior.FirstChildElement("country");auto e=old?static_cast<TiXmlElement *>(old->Clone()):new TiXmlElement("country");
        root->LinkEndChild(e);Remove(e,"objective");Remove(e,"assignment");
        e->SetAttribute("id",entry.first.c_str());e->SetAttribute("goal",p.goal.c_str());e->SetAttribute("enemy",p.enemy.c_str());
        e->SetAttribute("phase",static_cast<int>(p.phase));
#define FIELD(name) e->SetAttribute(#name,p.name)
        FIELD(started);FIELD(reviewed);FIELD(lastProgress);FIELD(due);FIELD(eta);FIELD(target);FIELD(stalls);FIELD(repairs);FIELD(completed);
        FIELD(avoidTarget);FIELD(avoidUntil);
        FIELD(destination);
        FIELD(observedRemaining);FIELD(observedDistance);FIELD(observedEnemy);FIELD(observedReady);
        FIELD(observedResources);
        FIELD(required);FIELD(assigned);FIELD(production);FIELD(reserveMoney);FIELD(reserveIndustry);
#undef FIELD
        for(int id:p.objectives){auto a=new TiXmlElement("objective");a->SetAttribute("area",id);e->LinkEndChild(a);}
"######],
        after: r######"bool Invalid(){WriteNativeLog("SaveGame","long campaign extension invalid; original retained");return false;}
void Remove(TiXmlElement *e,const char *name){while(auto child=e->FirstChildElement(name))e->RemoveChild(child);}
}

bool WriteLongCampaigns(ecFile *file){
    if(longCampaigns.empty())return true;
    TiXmlDocument doc;auto root=new TiXmlElement("campaigns");doc.LinkEndChild(root);
    root->SetAttribute("version",1);root->SetAttribute("map",g_GameManager.mapId);
    root->SetAttribute("round",g_GameManager.currentTurnNumMinusOne+1);root->SetAttribute("scenario",g_GameManager.battleFileName);
    for(const auto &entry:longCampaigns){
        CCountry *country=g_GameManager.FindCountry(entry.first.c_str());if(!country)continue;
        const auto &p=entry.second;
        TiXmlDocument prior;if(!p.extensions.empty())prior.Parse(p.extensions.c_str(),nullptr,TIXML_ENCODING_UTF8);
        auto old=prior.FirstChildElement("country");auto e=old?static_cast<TiXmlElement *>(old->Clone()):new TiXmlElement("country");
        root->LinkEndChild(e);Remove(e,"objective");Remove(e,"assignment");
        e->SetAttribute("id",entry.first.c_str());e->SetAttribute("goal",p.goal.empty()?"doctrine:idle":p.goal.c_str());e->SetAttribute("enemy",p.enemy.c_str());
        WriteGroundMemory(e,p.ground);
        e->SetAttribute("phase",static_cast<int>(p.phase));
#define FIELD(name) e->SetAttribute(#name,p.name)
        FIELD(started);FIELD(reviewed);FIELD(lastProgress);FIELD(due);FIELD(eta);FIELD(target);FIELD(stalls);FIELD(repairs);FIELD(completed);
        FIELD(avoidTarget);FIELD(avoidUntil);
        FIELD(destination);
        FIELD(observedRemaining);FIELD(observedDistance);FIELD(observedEnemy);FIELD(observedReady);
        FIELD(observedResources);
        FIELD(required);FIELD(assigned);FIELD(production);FIELD(reserveMoney);FIELD(reserveIndustry);
#undef FIELD
        for(int id:p.objectives){auto a=new TiXmlElement("objective");a->SetAttribute("area",id);e->LinkEndChild(a);}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICampaignSave.cpp",
        before: &[r######"    std::set<std::string> countries,assigned;std::set<int> areas;
    std::map<int,const SaveAreaInfo *> savedAreas;
    std::set<std::pair<int,int>> assignedSlots;
    for(const auto &c:core.countries)countries.insert(c.id);for(const auto &a:core.areas){areas.insert(a.id);savedAreas[a.id]=&a;}
    LongCampaigns restored;
    for(auto e=root->FirstChildElement("country");e;e=e->NextSiblingElement("country")){
        CampaignState p;std::string id;int phase;
        if(!Text(e,"id",id,64)||!countries.count(id)||restored.count(id)||!Text(e,"goal",p.goal,512)||!Text(e,"enemy",p.enemy,64,true)||
            (!p.enemy.empty()&&!countries.count(p.enemy))||!Integer(e,"phase",phase,0,static_cast<int>(CampaignPhase::Complete)))return Invalid();
        p.phase=static_cast<CampaignPhase>(phase);
#define FIELD(name,lo,hi) if(!Integer(e,#name,p.name,lo,hi))return Invalid()
        FIELD(started,0,round);FIELD(reviewed,-1,round);FIELD(lastProgress,0,round);FIELD(due,0,round+32);FIELD(eta,0,INT_MAX);
        FIELD(target,-1,32766);FIELD(stalls,0,1000000);FIELD(repairs,0,1000000);FIELD(completed,0,1000000);
        FIELD(avoidTarget,-1,32766);FIELD(avoidUntil,0,round+32);
        FIELD(destination,-1,32766);
        FIELD(observedRemaining,-1,65534);FIELD(observedDistance,-1,100000000);FIELD(observedEnemy,-1,10000000);FIELD(observedReady,0,100000000);
        FIELD(observedResources,-1,100000000);
        FIELD(required,0,20000000);FIELD(assigned,0,100000000);FIELD(production,-1,32766);FIELD(reserveMoney,0,10000000);FIELD(reserveIndustry,0,10000000);
#undef FIELD
        if((p.target>=0&&!areas.count(p.target))||(p.destination>=0&&!areas.count(p.destination))||
"######],
        after: r######"    std::set<std::string> countries,assigned;std::set<int> areas;
    std::map<int,const SaveAreaInfo *> savedAreas;
    std::set<std::pair<int,int>> assignedSlots;
    for(const auto &c:core.countries)countries.insert(c.id);for(const auto &a:core.areas){areas.insert(a.id);savedAreas[a.id]=&a;}
    LongCampaigns restored;
    for(auto e=root->FirstChildElement("country");e;e=e->NextSiblingElement("country")){
        CampaignState p;std::string id;int phase;
        if(!Text(e,"id",id,64)||!countries.count(id)||restored.count(id)||!Text(e,"goal",p.goal,512)||!Text(e,"enemy",p.enemy,64,true)||
            (!p.enemy.empty()&&!countries.count(p.enemy))||!Integer(e,"phase",phase,0,static_cast<int>(CampaignPhase::Complete)))return Invalid();
        p.phase=static_cast<CampaignPhase>(phase);
        if(!ReadGroundMemory(e,p.ground,areas,round))return Invalid();
#define FIELD(name,lo,hi) if(!Integer(e,#name,p.name,lo,hi))return Invalid()
        FIELD(started,0,round);FIELD(reviewed,-1,round);FIELD(lastProgress,0,round);FIELD(due,0,round+32);FIELD(eta,0,INT_MAX);
        FIELD(target,-1,32766);FIELD(stalls,0,1000000);FIELD(repairs,0,1000000);FIELD(completed,0,1000000);
        FIELD(avoidTarget,-1,32766);FIELD(avoidUntil,0,round+32);
        FIELD(destination,-1,32766);
        FIELD(observedRemaining,-1,65534);FIELD(observedDistance,-1,100000000);FIELD(observedEnemy,-1,10000000);FIELD(observedReady,0,100000000);
        FIELD(observedResources,-1,100000000);
        FIELD(required,0,20000000);FIELD(assigned,0,100000000);FIELD(production,-1,32766);FIELD(reserveMoney,0,10000000);FIELD(reserveIndustry,0,10000000);
#undef FIELD
        if((p.target>=0&&!areas.count(p.target))||(p.destination>=0&&!areas.count(p.destination))||
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"#include "AIPlans.h"
#include "AIOperations.h"
#include "AIGoals.h"
#include "../AreaMovementCost.h"
#include "../GameplayRules.h"
#include "../MedalRules.h"
#include "../ArmyTraits.h"
#include "../NativeAdjacency.h"
#include "../MapPerformance.h"
#include "../ConquestScenarioEvents.h"
#include <algorithm>
#include <cmath>
#include <set>

namespace AIStrategy {
namespace {
int Cost(CCountry *country, CardDef *card, int area) {
    int money = country->GetCardPrice(card), industry = country->GetCardIndustry(card);
    if (IsGameplayConstructionCard(card)) {
        money = GameplayConstructionPrice(country, card, area, false);
        industry = GameplayConstructionPrice(country, card, area, true);
    } else if (IsGameplayBuildingCard(card)) {
        money = GameplayBuildingPrice(card, area, false); industry = GameplayBuildingPrice(card, area, true);
"######],
        after: r######"#include "AIPlans.h"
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"}
void SetCard(ActionNode &action, CardDef *card, int area, int index = 0) {
    action.actionType = ActionNode::CARD_NODE; action.cardId = card->id;
    action.startAreaId = action.targetAreaId = area; action.armyIndex = index; action.x1888 = 0;
}
int DamageWorth(CArmy *army, int damage) {
    return static_cast<int>(std::min(100000LL, UnitStrategicValue(army) *
        static_cast<long long>(std::min(army->hp, damage)) / std::max(1, army->GetMaxStrength())));
}
int AirValue(CCountry *country, CArea *target, CardDef *card, bool purchaseReady = false, bool immediateAssault = false) {
    if (!target || target->armyCount == 0 || !Ready(country, card, target->id, -1, false, purchaseReady)) return 0;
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
        for (int i = 0; i < (bomber ? target->armyCount : 1); ++i) {
            CArmy *victim = target->GetArmy(i);
            const float falloff = bomber ? std::max(0.0f, 1.0f - i / 5.0f) : 1.0f;
            // Paid air cards use AirStrikes/ApplyResult damage, not unit matchup or water modifiers.
            const auto hit = PredictDiceDamage(ability->minAttack + extra, ability->maxAttack + extra, 1, 0, 0, 0,
                target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
                victim->hp, false, falloff);
            int recovery=GetArmyAbility(victim->level)->turnRecovery;
            if(victim->HasCard(COMMANDER)&&victim->country)
                recovery=std::max(recovery,GetCommanderAbility(victim->country->GetCommanderLevel())->armyAbility.turnRecovery);
            const int damage=static_cast<int>(hit.mean-(immediateAssault?0:std::max(0,recovery)*(1-hit.lethalLower)));
            value += DamageWorth(victim,std::max(0,damage));
            value += static_cast<int>((UnitStrategicValue(victim)/3+VictoryAttackValue(victim))*hit.lethalLower);
        }
    }
    // A card is spent once; troops and infrastructure keep contributing next turn.
    return value - Cost(country, card, target->id) * 2;
"######],
        after: r######"}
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
        for (int i = 0; i < (bomber ? target->armyCount : 1); ++i) {
            CArmy *victim = target->GetArmy(i);
            const float falloff = bomber ? std::max(0.0f, 1.0f - i / 5.0f) : 1.0f;
            // Paid air cards use AirStrikes/ApplyResult damage, not unit matchup or water modifiers.
            const auto hit = PredictDiceDamage(ability->minAttack + extra, ability->maxAttack + extra, 1, 0, 0, 0,
                target->installationType == ANTIAIRCRAFT ? 1.5f : target->installationType == RADAR ? 2.5f : 5.0f,
                victim->hp, false, falloff);
            if(hit.lethalLower<0.90)return 0;
            int recovery=GetArmyAbility(victim->level)->turnRecovery;
            if(victim->HasCard(COMMANDER)&&victim->country)
                recovery=std::max(recovery,GetCommanderAbility(victim->country->GetCommanderLevel())->armyAbility.turnRecovery);
            const int damage=static_cast<int>(hit.mean-(immediateAssault?0:std::max(0,recovery)*(1-hit.lethalLower)));
            value += DamageWorth(victim,std::max(0,damage));
            value += static_cast<int>((UnitStrategicValue(victim)/3+VictoryAttackValue(victim))*hit.lethalLower);
        }
    }
    // A card is spent once; troops and infrastructure keep contributing next turn.
    return value - Cost(country, card, target->id) * 2;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"    value += DefensePriority(country, area->id) * static_cast<int>(std::min<double>(need, power)) / std::max(1, need);
    if (offense > 0 && capturers == 0) value += ability->canOccupy ? 180 : -180;
    if (protection && screens == 0) value += support || !ability->canOccupy ? -600 : 350;
    if (support && guns >= screens + 1) value -= 250;
    if(defense>0&&DefenseDeadline(country,area->id)==1&&screens==0) {
        if(ability->counterMask==0)value-=600;
        else value+=300+static_cast<int>(std::min<double>(300,power));
    }
    if (offense > defense) value += std::min(120, ability->movement * 30);
    return value;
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
        after: r######"    value += DefensePriority(country, area->id) * static_cast<int>(std::min<double>(need, power)) / std::max(1, need);
    if (offense > 0 && capturers == 0) value += ability->canOccupy ? 180 : -180;
    if (protection && screens == 0) value += support || !ability->canOccupy ? -600 : 350;
    if (support && guns >= screens + 1) value -= 250;
    if(defense>0&&DefenseDeadline(country,area->id)==1&&screens==0) {
        if(ability->counterMask==0)value-=600;
        else value+=300+static_cast<int>(std::min<double>(300,power));
    }
    if (offense > defense) value += std::min(120, ability->movement * 30);
    return value;
}

const std::vector<int> &GroundFrontDistances(CCountry *country) {
    static PlanningDependency dependency;
    static CCountry *owner=nullptr;
    static std::vector<int> distance;
    if(owner==country&&dependency.Valid())return distance;
    PlanningReadScope read(dependency);WatchPlanningGoals();WatchPlanningRules();owner=country;
    distance.assign(g_Scene.GetNumAreas(),INT_MAX);
    using Node=std::pair<int,int>;
    std::priority_queue<Node,std::vector<Node>,std::greater<Node>> queue;
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);WatchPlanningTransit(id,country);
        if(!area||!area->info.enable||area->info.sea||area->country!=country)continue;
        for(int next:GetOutgoingAdjacentAreaIDs(&g_Scene,id)) {
            CArea *target=g_Scene.GetArea(next);WatchPlanningTransit(next,country);
            if(target&&target->info.enable&&!target->info.sea&&IsEnemy(country,target)) {
                distance[id]=0;queue.emplace(0,id);break;
            }
        }
    }
    while(!queue.empty()) {
        const auto current=queue.top();queue.pop();if(distance[current.second]!=current.first)continue;
        for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,current.second)) {
            CArea *area=g_Scene.GetArea(next);WatchPlanningTransit(next,country);
            if(!area||!area->info.enable||area->info.sea||area->country!=country)continue;
            const long long cost=current.first+static_cast<long long>(GetAreaTransitionMovementCost(next,current.second));
            if(cost>=distance[next])continue;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"            const int kind = IsLandCombat(army) ? 0 : army->IsNavy() ? 1 : 2;
            const int value = UnitStrategicValue(army);
            if (kind < bestKind || (kind == bestKind && value > bestValue)) {
                best = army; bestKind = kind; bestValue = value;
            }
        }
    }
    return best;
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
"######],
        after: r######"            const int kind = IsLandCombat(army) ? 0 : army->IsNavy() ? 1 : 2;
            const int value = UnitStrategicValue(army);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"    CardDef *supply = CObjectDef::Instance()->GetCardDef(SUPPLY_LINE_CARD, country);
    if ((before.deathChance > 0.10 || IsLowHealth(army, 0.5f)) && Ready(country, supply, source->id, -1, true)) {
        int missing = 0;
        for (int i = 0; i < source->armyCount; ++i) {
            CArmy *unit = source->GetArmy(i);
            missing += UnitStrategicValue(unit) * std::max(0, unit->GetMaxStrength() - unit->hp) / std::max(1, unit->GetMaxStrength());
        }
        const int value = missing * 3 - Cost(country, supply, source->id);
        if (value > best) { best = value; SetCard(action, supply, source->id); }
    }
    for (CARD_ID id : {AIR_STRIKE_CARD, BOMBER_CARD, NUCLEAR_BOMB_CARD}) {
        CardDef *card = CObjectDef::Instance()->GetCardDef(id, country);
        if (before.killChance >= 0.90 && before.deathChance <= 0.05 && target->armyCount == 1) continue;
        int value = AirValue(country, target, card, false, true);
        if (value > best) { best = value; SetCard(action, card, target->id); }
    }
    return best > 40;
}

bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly) {
    MAP_TIMING_SCOPE("ai-cards");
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
"######],
        after: r######"    CardDef *supply = CObjectDef::Instance()->GetCardDef(SUPPLY_LINE_CARD, country);
    if ((before.deathChance > 0.10 || IsLowHealth(army, 0.5f)) && Ready(country, supply, source->id, -1, true)) {
        int missing = 0;
        for (int i = 0; i < source->armyCount; ++i) {
            CArmy *unit = source->GetArmy(i);
            missing += UnitStrategicValue(unit) * std::max(0, unit->GetMaxStrength() - unit->hp) / std::max(1, unit->GetMaxStrength());
        }
        const int value = missing * 3 - Cost(country, supply, source->id);
        if (value > best) { best = value; SetCard(action, supply, source->id); }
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"        }
        if (id == AIRBORNE_FORCE_CARD && card->type == AIR_FORCE_TYPE_CARD) {
            std::set<int> targets;
            for (int area : country->areaIdList) {
                CArea *airport = g_Scene.GetArea(area);
                if (!airport || airport->info.constructionType != AIRPORT) continue;
                for (int target : PlanningRadiusAreas(area, country->AirstrikeRadius())) targets.insert(target);
            }
            for (int id : targets) {
                CArea *target = g_Scene.GetArea(id);
                if (target->country == country || !Ready(country, card, id, -1, false, true)) continue;
                ArmyDef *infantry = CObjectDef::Instance()->GetArmyDef(INFANTRY, country->name);
                if (!infantry || FutureEnemyPower(country, id) > infantry->hp * 2) continue;
                const int value = AreaObjectiveValue(country, target) - Cost(country, card, id);
                if (value > best) { best = value; SetCard(action, card, id); }
            }
            continue;
        }
        if (id == COMMANDER_CARD && card->type == STRATEGY_TYPE_CARD) {
            CArmy *army = PreferredCommanderArmy(country);
            if (army) {
"######],
        after: r######"        }
        if (id == AIRBORNE_FORCE_CARD && card->type == AIR_FORCE_TYPE_CARD) {
            std::set<int> targets;
            for (int area : country->areaIdList) {
                CArea *airport = g_Scene.GetArea(area);
                if (!airport || airport->info.constructionType != AIRPORT) continue;
                for (int target : PlanningRadiusAreas(area, country->AirstrikeRadius())) targets.insert(target);
            }
            for (int id : targets) {
                CArea *target = g_Scene.GetArea(id);
                if (!IsCaptureObjective(country,target)||target->armyCount>0||target->info.sea||
                    (target->info.constructionType==NO_CONSTRUCTION&&target->info.areaType==NORMAL)||
                    !GroundFoughtHere(country,id)||GroundOccupierAvailable(country,id,false)||
                    country->money<4LL*std::max(0,country->GetCardPrice(card))||
                    country->industry<4LL*std::max(0,country->GetCardIndustry(card))||!Ready(country,card,id,-1,false,true))continue;
                ArmyDef *infantry = CObjectDef::Instance()->GetArmyDef(INFANTRY, country->name);
                if (!infantry || FutureEnemyPower(country, id) > infantry->hp * 2) continue;
                const int value = AreaObjectiveValue(country, target) - Cost(country, card, id);
                if (value > best) { best = value; SetCard(action, card, id); }
            }
            continue;
        }
        if (id == COMMANDER_CARD && card->type == STRATEGY_TYPE_CARD) {
            CArmy *army = PreferredCommanderArmy(country);
            if (army) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"                    if (id == DEFEND_ART_CARD && threat > 0) value = std::min(240, threat / 3) + army->GetNumDices() * 12;
                    if (id == ASSAULT_ART_CARD && opportunity > 0) value = army->GetNumDices() * 20 + std::min(180, opportunity / 6);
                    value -= Cost(country, card, areaId);
                    if (value > best) { best = value; SetCard(action, card, areaId, index); }
                }
                continue;
            }
            const bool emergency = DefenseNeed(country, areaId) > 0;
            if (!Ready(country, card, areaId, -1, emergency, true)) continue;
            int value = 0;
            if (card->type == ARMY_TYPE_CARD || card->type == NAVY_TYPE_CARD) value = RecruitmentValue(country, area, card);
            else if (IsGameplayBuildingCard(card)) value = 160 + EconomicAreaValue(areaId) / 4 - Cost(country, card, areaId) / 2;
            else if (id == CITY_CARD || id == INDUSTRY_CARD) {
                const bool industry = id == INDUSTRY_CARD;
                const int level = industry ? area->GetIndustryLevel() : area->GetCityLevel();
                const int delta = GameplayConstructionIncome(industry, level + 1) - GameplayConstructionIncome(industry, level);
                value = delta * (industry && country->industry < country->money / 2 ? 18 : 12) - Cost(country, card, areaId);
                if (OffensiveRecruitmentNeed(country, areaId) > 0) value += 120;
            } else if (id == AIRPORT_CARD) {
                for (const auto &entry : PlanningArmies()) {
                    CArea *enemy = g_Scene.GetArea(entry.second);
"######],
        after: r######"                    if (id == DEFEND_ART_CARD && threat > 0) value = std::min(240, threat / 3) + army->GetNumDices() * 12;
                    if (id == ASSAULT_ART_CARD && opportunity > 0) value = army->GetNumDices() * 20 + std::min(180, opportunity / 6);
                    value -= Cost(country, card, areaId);
                    if (value > best) { best = value; SetCard(action, card, areaId, index); }
                }
                continue;
            }
            const bool emergency = DefenseNeed(country, areaId) > 0;
            if (!Ready(country, card, areaId, -1, emergency, true)) continue;
            int value = 0;
            if (card->type == ARMY_TYPE_CARD) continue;
            if (card->type == NAVY_TYPE_CARD) value = RecruitmentValue(country, area, card);
            else if (IsGameplayBuildingCard(card)) value = 160 + EconomicAreaValue(areaId) / 4 - Cost(country, card, areaId) / 2;
            else if (id == CITY_CARD || id == INDUSTRY_CARD) {
                const bool industry = id == INDUSTRY_CARD;
                const int level = industry ? area->GetIndustryLevel() : area->GetCityLevel();
                const int delta = GameplayConstructionIncome(industry, level + 1) - GameplayConstructionIncome(industry, level);
                value = delta * (industry && country->industry < country->money / 2 ? 18 : 12) - Cost(country, card, areaId);
                if (OffensiveRecruitmentNeed(country, areaId) > 0) value += 120;
            } else if (id == AIRPORT_CARD) {
                for (const auto &entry : PlanningArmies()) {
                    CArea *enemy = g_Scene.GetArea(entry.second);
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
}
"######],
        after: r######"#pragma once
struct CCountry;
struct CArmy;
struct ActionNode;
namespace AIStrategy {
CArmy *PreferredCommanderArmy(CCountry *country);
bool PrepareAttack(CCountry *country, const ActionNode &attack, ActionNode &card);
bool ChooseEconomicAction(CCountry *country, ActionNode &action, bool campaignOnly = false);
bool ChooseGarrisonRelief(CCountry *country,ActionNode &action);
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[r######"#include "easytech.h"
#include "AIGoals.h"
#include "AIPlanningCache.h"
#include "../GameplayRulesInternal.h"
#include "../BattleVictoryConditions.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
#include <algorithm>
#include <map>
#include <vector>

namespace AIStrategy {
"######],
        after: r######"#include "easytech.h"
#include "AIGoals.h"
#include "AICampaign.h"
#include "AIPlanningCache.h"
#include "../GameplayRulesInternal.h"
#include "../BattleVictoryConditions.h"
#include "../DiplomacySystem.h"
#include "../MapPerformance.h"
#include <algorithm>
#include <map>
#include <vector>

namespace AIStrategy {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[r######"}
bool IsDefeatRelevantArea(CCountry *country, CArea *area) { return country && area && Core(country, area); }
void ResetVictoryPriorities() { priorities.Clear(); areaValues.clear(); economicValues.clear(); armyValues.clear(); attackValues.clear(); }
unsigned int VictoryPriorityRevision() { return priorityRevision; }
void RefreshVictoryPriorities(CCountry *country) {
    if (priorities.Valid()) return;
    MAP_TIMING_SCOPE("ai-victory-priorities");
    PlanningReadScope scope(priorities);
    WatchPlanningGoals(); WatchPlanningBudget();
    const auto previousAreas=areaValues, previousEconomy=economicValues;
    areaValues.assign(g_Scene.GetNumAreas(), 0); economicValues.assign(areaValues.size(), 0); armyValues.clear(); attackValues.clear();
    std::map<std::string, CArmy *> identities;
    for (CCountry *owner : g_GameManager.allCountry) {
        if (!owner || owner->defeated) continue;
        std::vector<CArea *> cores;
        std::vector<CArmy *> armies;
        for (int id : owner->areaIdList) {
            CArea *area = g_Scene.GetArea(id);
            if (!area || !area->info.enable || area->country != owner) continue;
            if (Core(owner, area)) cores.push_back(area);
"######],
        after: r######"}
bool IsDefeatRelevantArea(CCountry *country, CArea *area) { return country && area && Core(country, area); }
void ResetVictoryPriorities() { priorities.Clear(); areaValues.clear(); economicValues.clear(); armyValues.clear(); attackValues.clear(); }
unsigned int VictoryPriorityRevision() { return priorityRevision; }
void RefreshVictoryPriorities(CCountry *country) {
    if (priorities.Valid()) return;
    MAP_TIMING_SCOPE("ai-victory-priorities");
    PlanningReadScope scope(priorities);
    WatchPlanningGoals(); WatchPlanningBudget();
    const auto previousAreas=areaValues, previousEconomy=economicValues;
    RefreshGroundPriorities(country);
    areaValues.assign(g_Scene.GetNumAreas(), 0); economicValues.assign(areaValues.size(), 0); armyValues.clear(); attackValues.clear();
    std::map<std::string, CArmy *> identities;
    for (CCountry *owner : g_GameManager.allCountry) {
        if (!owner || owner->defeated) continue;
        std::vector<CArea *> cores;
        std::vector<CArmy *> armies;
        for (int id : owner->areaIdList) {
            CArea *area = g_Scene.GetArea(id);
            if (!area || !area->info.enable || area->country != owner) continue;
            if (Core(owner, area)) cores.push_back(area);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[r######"        CCountry *player = BattleObjectivePlayer(&g_GameManager);
        if (player && (player == country || AreDiplomaticAllies(player, country) ||
            CanCountryInitiateAttack(country, player, IsDiplomacyAiControlled(country)))) {
            for (int id : areas) AddArea(id, 6000);
            for (const auto &id : armies) {
                const auto found = identities.find(id);
                if (found != identities.end()) ArmyGoal(country, player, found->second, 6000);
            }
        }
    }
    // Unit movement and ordinary captures often leave every strategic site
    // value unchanged. Do not force a full-map objective rebuild in that case.
    if(previousAreas!=areaValues||previousEconomy!=economicValues)++priorityRevision;
}
int VictoryAreaValue(CArea *area) { return area && area->id >= 0 && area->id < static_cast<int>(areaValues.size()) ? areaValues[area->id] : 0; }
int VictoryArmyValue(CArmy *army) { const auto found = armyValues.find(army); return found == armyValues.end() ? 0 : found->second; }
int VictoryAttackValue(CArmy *army) { const auto found = attackValues.find(army); return found == attackValues.end() ? VictoryArmyValue(army) : found->second; }
int EconomicAreaValue(int id) { return id >= 0 && id < static_cast<int>(economicValues.size()) ? std::min(2000, economicValues[id]) : 0; }
}
"######],
        after: r######"        CCountry *player = BattleObjectivePlayer(&g_GameManager);
        if (player && (player == country || AreDiplomaticAllies(player, country) ||
            CanCountryInitiateAttack(country, player, IsDiplomacyAiControlled(country)))) {
            for (int id : areas) AddArea(id, 6000);
            for (const auto &id : armies) {
                const auto found = identities.find(id);
                if (found != identities.end()) ArmyGoal(country, player, found->second, 6000);
            }
        }
    }
    for(int id=0;id<g_Scene.GetNumAreas();++id)areaValues[id]+=GroundAreaPriority(country,g_Scene.GetArea(id));
    // Unit movement and ordinary captures often leave every strategic site
    // value unchanged. Do not force a full-map objective rebuild in that case.
    if(previousAreas!=areaValues||previousEconomy!=economicValues)++priorityRevision;
}
int VictoryAreaValue(CArea *area) { return area && area->id >= 0 && area->id < static_cast<int>(areaValues.size()) ? areaValues[area->id] : 0; }
int VictoryArmyValue(CArmy *army) { const auto found = armyValues.find(army); return found == armyValues.end() ? 0 : found->second; }
int VictoryAttackValue(CArmy *army) { const auto found = attackValues.find(army); return found == attackValues.end() ? VictoryArmyValue(army) : found->second; }
int EconomicAreaValue(int id) { return id >= 0 && id < static_cast<int>(economicValues.size()) ? std::min(2000, economicValues[id]) : 0; }
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"        EraseApproach(oldest);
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
"######],
        after: r######"        EraseApproach(oldest);
    }
    auto &cached = approachCache[army]; cached.used = ++approachClock;
    cached.dependency.OnInvalidate(ApproachInvalidated,army);
    if (cached.dependency.Valid()) {
        PublishApproach(army,source->id,index,cached.revision,cached.attacks,cached.deployments);
        return;
    }
    PlanningReadScope scope(cached.dependency);
    MAP_TIMING_SCOPE("ai-approaches");
    PlanningArmySource(army);WatchPlanningCombatArmy(army);WatchPlanningRules();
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"        if (unit.position == unit.source->id) return false;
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
                if (!SustainableAttack(unit.army,forecast,hp[i])) break;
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
"######],
        after: r######"        if (unit.position == unit.source->id) return false;
        const int free = GetAreaUnitCapacity(unit.position) - GetAreaOccupiedUnitCount(g_Scene.GetArea(unit.position));
        if (arriving[unit.position] >= free) return true;
        ++arriving[unit.position]; return false;
    }), candidates.end());
    std::vector<int> hp, budgets, defended;
    std::vector<bool> used(candidates.size(), false), withdrawn(candidates.size(), false);
    for (const auto &unit : candidates) hp.push_back(unit.army->hp);
    for (int i = 0; i < target->armyCount; ++i) defended.push_back(target->GetArmy(i)->hp);
    int front = 0, loss = 0, capturer = -1;
    std::vector<int> firstHp,firstDefended;
    std::vector<bool> firstUsed;
    int firstLoss=0,firstCapturer=-1,firstGain=0;
    bool pressureExchange=false;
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
                const bool pressure=round==0&&unit.position==unit.source->id&&hp[i]==unit.army->hp&&
                    CongestedGroundExchange(unit.source,unit.army,target,forecast);
                if (!SustainableAttack(unit.army,forecast,hp[i])&&!pressure) break;
                pressureExchange|=pressure;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"            if (capturer < 0) for (size_t i = 0; i < candidates.size(); ++i) {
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
"######],
        after: r######"            if (capturer < 0) for (size_t i = 0; i < candidates.size(); ++i) {
                const auto &unit = candidates[i];
                if (hp[i] > 0 && !withdrawn[i] && CanCapture(unit, target) && g_Scene.CheckAdjacent(unit.position, target->id) &&
                    budgets[i] >= GetArmyTransitionMovementCost(unit.army, unit.position, target->id)) {
                    capturer = static_cast<int>(i); used[i] = true; break;
                }
            }
            if (capturer >= 0) { result.turns = round + 1; break; }
        }
        if (round == 0) {
            firstHp=hp;firstDefended=defended;firstUsed=used;firstLoss=loss;firstCapturer=capturer;
            for(int j=0;j<target->armyCount;++j) {
                CArmy *defender=target->GetArmy(j);
                firstGain+=LossValue(defender,std::max(0,defender->hp-defended[j]));
            }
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"                    loss += LossValue(candidates[chosen].army, std::min(hp[chosen], response.damage));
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
"######],
        after: r######"                    loss += LossValue(candidates[chosen].army, std::min(hp[chosen], response.damage));
                    hp[chosen] = std::max(0, hp[chosen] - response.damage);
                    defended[j] = std::max(0, defended[j] - response.counter);
                    movement = CombatMovementAfterAttack(defender, g_Scene.GetArea(candidates[chosen].staging), movement, hp[chosen] == 0, false);
                    if (defender->basicAbilities->mobileRetreat) break;
                }
            }
            while (front < static_cast<int>(defended.size()) && defended[front] == 0) ++front;
        }
    }
    // Keep the complete two-wave forecast, but never discard a profitable volley
    // merely because no occupier can finish the whole stack this turn.
    const bool immediateVolley=result.turns!=1&&firstGain>0&&(firstGain>=firstLoss||pressureExchange);
    if(immediateVolley) {
        hp=std::move(firstHp);defended=std::move(firstDefended);used=std::move(firstUsed);
        loss=firstLoss;capturer=firstCapturer;result.turns=1;
    }
    if (result.turns == 0) return result;
    const bool cleared=std::all_of(defended.begin(),defended.end(),[](int health){return health==0;});
    const bool captured=cleared&&capturer>=0;
    int defeatedValue = 0;
    int victory = 0;
    for (int i = 0; i < target->armyCount; ++i) {
        CArmy *defender=target->GetArmy(i);
        defeatedValue += static_cast<int>(UnitStrategicValue(defender)*
            static_cast<long long>(std::max(0,defender->hp-defended[i]))/std::max(1,defender->hp));
        if(defended[i]==0)victory += VictoryAttackValue(defender);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"        for(int j=0;j<source->armyCount;++j) {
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
"######],
        after: r######"        for(int j=0;j<source->armyCount;++j) {
            CArmy *army=source->GetArmy(j);before.emplace_back(army);
            int remaining=army->hp;
            for(size_t i=0;i<candidates.size();++i)if(used[i]&&candidates[i].army==army) {
                remaining=candidates[i].position!=id||static_cast<int>(i)==capturer?0:hp[i];
                releasesGuard|=garrisons.count(army)!=0;
            }
            after.emplace_back(army,0,remaining);
        }
        const int prior=AssessDefense(source,before,deadline).danger;
        const int following=AssessDefense(source,after,deadline,result.turns==1&&cleared?target->id:-1).danger;
        if(releasesGuard&&(result.turns>1||following>prior))return Operation{};
        risk+=static_cast<int>((120+AreaObjectiveValue(planningCountry,source)*2LL)*std::max(0,following-prior)/1024);
    }
    for (const auto &entry : positionPower) {
        const int pressure = cleared?EnemyPowerAfterCapture(planningCountry, entry.first, target->id):
            ExpectedEnemyPower(planningCountry,entry.first);
        const int exposed = std::max(0, pressure - entry.second);
        risk += static_cast<int>((AreaObjectiveValue(planningCountry, g_Scene.GetArea(entry.first)) + 300) *
            static_cast<long long>(exposed) / std::max(1, pressure));
    }
    const long long income = std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL;
    const long long benefit = (captured?160+AreaObjectiveValue(planningCountry,target)+std::min(500LL,income*3):0)+
        defeatedValue*2LL+victory+(cleared?CapturedThreatRelief(planningCountry,target->id):0);
    result.value = static_cast<int>(std::max(0LL, std::min(12000LL, (benefit - loss * 3LL - risk) / result.turns)));
    if(immediateVolley&&pressureExchange&&risk==0)result.value=std::max(240,result.value);
    else if(immediateVolley&&firstGain>loss+static_cast<long long>(risk))
        result.value=std::max(result.value,std::min(12000,firstGain-loss-risk));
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"    if(!cached.value.units.empty()&&allocated.count(cached.value.units.front().army))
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
}

void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    ResetDeploymentCosts();
    std::map<CArmy *,Order> previousGarrisons;
    if(planningCountry==country&&operationEpoch==PlanningEpoch())previousGarrisons.swap(garrisons);
"######],
        after: r######"    if(!cached.value.units.empty()&&allocated.count(cached.value.units.front().army))
        return EvaluateDeployment(target,candidates,allocated);
    return cached.value;
}

struct CachedOperation {
    PlanningDependency dependency;
    std::vector<Participant> candidates;
    std::vector<unsigned char> context;
    Operation value;
};

Operation EvaluateOperation(CArea *target,const std::vector<Participant> &candidates,
                            const AllocatedArmies &allocated,bool deployment) {
    if(deployment)return EvaluateExpansion(target,candidates,allocated);
    auto compute=[&](){return Evaluate(target,candidates,allocated);};
    if(candidates.size()>256)return compute();
    static std::map<std::pair<int,std::vector<unsigned char>>,CachedOperation> cache;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){cache.clear();cells=0;epoch=PlanningEpoch();}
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
    // Unrestricted ranking, minimal defense and final allocations repeatedly
    // revisit different rosters for one target. Retain each exact context so
    // those phases do not overwrite each other's otherwise reusable forecast.
    const auto key=std::make_pair(target->id,context);
    auto found=cache.find(key);
    if(found==cache.end()) {
        while(!cache.empty()&&(cache.size()>=4096||cells+candidates.size()>131072)) {
            cells-=cache.begin()->second.candidates.size();cache.erase(cache.begin());
        }
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.context==context&&
       cached.candidates==candidates&&cached.dependency.Valid())return cached.value;
    if(cells-cached.candidates.size()+candidates.size()>131072)return compute();
    PlanningReadScope read(cached.dependency);
    // Allocation flags and local objectives are checked independently. A ground
    // volley does not consume the national budget or remote territory state.
    WatchPlanningRules();PlanningArea(target->id);
    for(const auto &unit:candidates) {
        PlanningCombatStack(unit.source->id);PlanningCombatStack(unit.position);PlanningCombatStack(unit.staging);
        if(unit.round==0)WatchPlanningArmyMovement(unit.source->id,unit.index);
        else WatchPlanningFutureArmyMovement(unit.source->id,unit.index);
    }
    cells-=cached.candidates.size();cached.candidates=candidates;cells+=cached.candidates.size();
    cached.context=std::move(context);
    cached.value=compute();
    return cached.value;
}
}

void BeginOperations(CCountry *country) {
    MAP_TIMING_SCOPE("ai-operations");
    ResetDeploymentCosts();
    std::map<CArmy *,Order> previousGarrisons;
    if(planningCountry==country&&operationEpoch==PlanningEpoch())previousGarrisons.swap(garrisons);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0,fixedPower=0,quota=0;
        std::vector<Participant> candidates,chosen;
        std::vector<DefenseUnit> guards;
        DefenseForecast forecast;
    };
    std::vector<DefenseSite> sites;
    for(const auto &entry:deployments) {
        CArea *area=g_Scene.GetArea(entry.first);
        if(!area||area->country!=country||DefenseDeadline(country,area->id)<=0||
           RequiredDefense(country,area->id)<=0)continue;
        DefenseSite site;site.area=area;site.turns=DefenseDeadline(country,area->id);
        site.weight=std::max(80,GarrisonSiteValue(country,area));
        site.freeSlots=std::max(0,GetAreaUnitCapacity(area->id)-GetAreaOccupiedUnitCount(area));
        for(const auto &candidate:entry.second) {
            CArmy *army=candidate.army;
            const bool stationed=candidate.source->id==area->id;
            const auto prior=previousGarrisons.find(army);
            const bool prepared=prior!=previousGarrisons.end()&&prior->second.target==area->id;
            if(site.turns==2&&!stationed&&candidate.waitable&&!prepared)continue;
"######],
        after: r######"    }
    struct DefenseSite {
        CArea *area; int turns,weight,freeSlots,arriving=0,power=0,fixedPower=0,quota=0;
        std::vector<Participant> candidates,chosen;
        std::vector<DefenseUnit> guards;
        DefenseForecast forecast;
    };
    std::vector<DefenseSite> sites;
    for(const auto &entry:deployments) {
        CArea *area=g_Scene.GetArea(entry.first);
        if(!area||area->country!=country||DefenseDeadline(country,area->id)!=1||
           RequiredDefense(country,area->id)<=0)continue;
        DefenseSite site;site.area=area;site.turns=DefenseDeadline(country,area->id);
        site.weight=std::max(80,GarrisonSiteValue(country,area));
        site.freeSlots=std::max(0,GetAreaUnitCapacity(area->id)-GetAreaOccupiedUnitCount(area));
        for(const auto &candidate:entry.second) {
            CArmy *army=candidate.army;
            const bool stationed=candidate.source->id==area->id;
            const auto prior=previousGarrisons.find(army);
            const bool prepared=prior!=previousGarrisons.end()&&prior->second.target==area->id;
            if(site.turns==2&&!stationed&&candidate.waitable&&!prepared)continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"                recruitment[unit.source->id] = std::max(recruitment[unit.source->id], need);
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
"######],
        after: r######"                recruitment[unit.source->id] = std::max(recruitment[unit.source->id], need);
        }
    }
    std::vector<size_t> rankOrder;
    rankOrder.reserve(ranked.size());
    for(size_t i=0;i<ranked.size();++i)rankOrder.push_back(i);
    std::stable_sort(rankOrder.begin(), rankOrder.end(), [&](size_t left, size_t right) {
        const auto &a=ranked[left],&b=ranked[right];
        return a.value != b.value ? a.value > b.value : a.target < b.target;
    });
    std::vector<int> breakthroughTargets;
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
        const bool changed = !primary || (rank.deployment&&!rank.defense ?
            std::any_of(rank.units.begin(),rank.units.end(),assigned) :
            std::any_of(candidates.begin(),candidates.end(),assigned));
        Operation recalculated;
        if(changed)recalculated=EvaluateOperation(g_Scene.GetArea(rank.target),candidates,allocated,rank.deployment);
        const auto &operation=changed?recalculated:rank;
        if (operation.value <= 0) continue;
        if(primary&&!existingFront&&!operation.deployment)breakthroughTargets.push_back(operation.target);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.cpp",
        before: &[r######"    // A complete minimal holding roster includes replacements which must arrive
    // before the valuable resident can leave. Replanning follows every action.
    if(site->GetArmyIdx(army)>=0)return true;
    const int from=PlanningArmyArea(army);
    if(DefenseDeadline(planningCountry,order->second.target)==2&&order->second.step==from)return true;
    if(order->second.step<0||!army->active||army->movement<=0)return false;
    CArea *source=PlanningArea(from);
    if(!source||source->country!=planningCountry||order->second.step==from||
       !PlanningCanMove(from,order->second.step,source->GetArmyIdx(army)))return false;
    return true;
}
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
int ChooseGarrisonMove(CCountry *country,int &source,int &index,int &target) {
    int best=0;
    for(const auto &entry:garrisons) {
        CArmy *army=entry.first;const auto &order=entry.second;
        if(!GarrisonReserved(army))continue;
"######],
        after: r######"    // A complete minimal holding roster includes replacements which must arrive
    // before the valuable resident can leave. Replanning follows every action.
    if(site->GetArmyIdx(army)>=0)return true;
    const int from=PlanningArmyArea(army);
    if(DefenseDeadline(planningCountry,order->second.target)==2&&order->second.step==from)return true;
    if(order->second.step<0||!army->active||army->movement<=0)return false;
    CArea *source=PlanningArea(from);
    if(!source||source->country!=planningCountry||order->second.step==from||
       !PlanningCanMove(from,order->second.step,source->GetArmyIdx(army)))return false;
    return true;
}
bool GroundAttackAvailable(CCountry *country,int target) {
    if(planningCountry!=country)return false;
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
    }
    const auto found=operationTargets.find(target);if(found==operationTargets.end())return false;
    for(const auto &unit:found->second)if(unit.round==0&&unit.army->active&&unit.army->movement>0&&
        IsLandCombat(unit.army)&&unit.army->basicAbilities->canOccupy&&!GarrisonReserved(unit.army)&&
        !g_Scene.GetArea(unit.position)->info.sea&&g_Scene.CheckAdjacent(unit.position,target)&&
        unit.remaining>=GetArmyTransitionMovementCost(unit.army,unit.position,target)&&
        DefenseAllowsDeparture(unit.source,{unit.army},target))return true;
    return false;
}
bool GarrisonTransfer(CArmy *army,int target) {
    auto order=garrisons.find(army);
    return order!=garrisons.end()&&(target==order->second.step||target==order->second.target);
}
int ChooseGarrisonMove(CCountry *country,int &source,int &index,int &target) {
    int best=0;
    for(const auto &entry:garrisons) {
        CArmy *army=entry.first;const auto &order=entry.second;
        if(!GarrisonReserved(army))continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIOperations.h",
        before: &[r######"bool GarrisonTransfer(CArmy *army, int target);
int ChooseGarrisonMove(CCountry *country, int &source, int &index, int &target);
int OperationAttackValue(CArmy *army, int target);
int AssignedActionCost(CArmy *army, int destination);
int UnitBattleOpportunity(CArmy *army);
bool OperationMove(CArmy *army, int &target, int &value);
std::array<int,12> ReadOperationMoveInputs(CArmy *army);
bool OperationAssigned(CArmy *army);
void CommitOperationAction(CArmy *army, int target, bool attack);
int OffensiveRecruitmentNeed(CCountry *country, int area);
}
"######],
        after: r######"bool GarrisonTransfer(CArmy *army, int target);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"#include "../MapAreaSpatialIndex.h"
#include "../NativeAdjacency.h"
#include <algorithm>
#include <array>
#include <limits>
#include <tuple>
#include <list>
#include <queue>
#include <functional>
#include <unordered_map>

namespace AIStrategy {
namespace {
struct TransitProfile {
    CCountry *owner = nullptr, *occupant = nullptr;
    bool enabled = false, sea = false, landSpace = false, navySpace = false, foreignOccupied = false;
    bool operator==(const TransitProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,landSpace,navySpace,foreignOccupied) ==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.landSpace,other.navySpace,other.foreignOccupied);
    }
};
struct TransitWatch { int key = -1; TransitProfile value; };
struct ApproachWatch { int key = -1; unsigned char value = 0; bool current = false; };
unsigned char ReadApproachClass(CArea *area,CCountry *country) {
    if(!area||!area->info.enable||area->info.sea)return 0;
    const bool allied=AreDiplomaticAllies(country,area->country);
    const bool enemy=area->country&&!allied&&CanCountryInitiateAttack(country,area->country,true);
    const bool passable=!area->country||area->country==country||allied||enemy;
    return static_cast<unsigned char>((passable?1:0)|(enemy?2:0));
}
struct ArmyMovementProfile {
    int source=-1;
"######],
        after: r######"#include "../MapAreaSpatialIndex.h"
#include "../NativeAdjacency.h"
#include <algorithm>
#include <array>
#include <limits>
#include <tuple>
#include <list>
#include <queue>
#include <functional>
#include <unordered_map>
#include <pthread.h>
#include <cstdlib>

namespace AIStrategy {
namespace {
struct TransitProfile {
    CCountry *owner = nullptr, *occupant = nullptr;
    bool enabled = false, sea = false, foreignOccupied = false;
    bool operator==(const TransitProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,foreignOccupied) ==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.foreignOccupied);
    }
};
struct CapacityWatch { int key=-1;bool value=false,current=false; };
struct TransitWatch { int key = -1; TransitProfile value;CapacityWatch capacity[2]; };
struct ApproachWatch { int key = -1; unsigned char value = 0; bool current = false; };
unsigned char ReadApproachClass(CArea *area,CCountry *country) {
    if(!area||!area->info.enable||area->info.sea)return 0;
    const bool allied=AreDiplomaticAllies(country,area->country);
    const bool enemy=area->country&&!allied&&CanCountryInitiateAttack(country,area->country,true);
    const bool passable=!area->country||area->country==country||allied||enemy;
    return static_cast<unsigned char>((passable?1:0)|(enemy?2:0));
}
struct ArmyMovementProfile {
    int source=-1;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    ArmyDef *ability=nullptr;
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
    // Defeated countries never act, even when diplomacy is disabled. Preserve
    // the existing diplomacy-only territory scan instead of adding it per army.
    values[12]=!owner->defeated&&(!IsDiplomacyEnabled()||!owner->IsConquested());
    return values;
}
struct State {
    std::uint64_t epoch = 1, clock = 0;
    std::uint64_t strategicRevision = 0;
    bool reindex = true;
    int count = -1, round = -1, diplomacy = -1;
    int money = 0, industry = 0, tech = -1;
    std::vector<std::pair<std::string,int>> resources;
    CCountry *country = nullptr;
    std::vector<std::vector<std::pair<PlanningDependency *,std::size_t>>> observers;
    std::vector<std::uint64_t> lastRead;
    std::uint64_t readClock = 0;
    std::map<CCountry *, std::vector<TransitWatch>> transit;
    std::map<CCountry *, std::vector<ApproachWatch>> approaches;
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
"######],
        after: r######"    ArmyDef *ability=nullptr;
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
CombatAreaProfile ReadCombatAreaProfile(int id) {
    CArea *area=g_Scene.GetArea(id);CombatAreaProfile result;result.owner=area->country;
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
    CCountry *owner=nullptr,*occupant=nullptr;
    bool enabled=false,sea=false,occupied=false,vacatable=false;
    int attackBonus=0;
    bool operator==(const ProjectionProfile &other) const {
        return std::tie(owner,occupant,enabled,sea,occupied,vacatable,attackBonus)==
               std::tie(other.owner,other.occupant,other.enabled,other.sea,other.occupied,other.vacatable,other.attackBonus);
    }
};
struct ProjectionWatch { int key=-1; ProjectionProfile value; };
struct CombatStackProfile {
    CombatAreaProfile area;
    std::vector<std::pair<CArmy *,CombatArmyProfile>> units;
    std::array<CArmy *,3> pending{};
    bool enabled=false;
    bool operator==(const CombatStackProfile &other) const {
        return area==other.area&&units==other.units&&pending==other.pending&&enabled==other.enabled;
    }
};
struct CombatStackWatch { int key=-1;CombatStackProfile value; };
CombatStackProfile ReadCombatStackProfile(int id) {
    CArea *area=g_Scene.GetArea(id);CombatStackProfile result;
    result.area=ReadCombatAreaProfile(id);result.enabled=area->info.enable;
    result.pending={{area->armyDrafting,area->armyMovingIn,area->armyMovingToFront}};
    result.units.reserve(area->armyCount);
    for(int i=0;i<area->armyCount;++i) {
        CArmy *army=area->GetArmy(i);
        result.units.emplace_back(army,army?ReadCombatArmyProfile(army):CombatArmyProfile{});
    }
    return result;
}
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
    // Capacity has separate dependencies: ownership and passage queries must
    // not rebuild when only an unused land/naval slot count changes.
    return result;
}
std::array<int,13> ReadCountryRules(CCountry *owner) {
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
    std::map<CArmy *, int> armies;
    // Preserve the ordered roster for planning ties; use a separate lookup index.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    size_t radiusCells = 0, rangeCells = 0;
};
__attribute__((noinline,cold))
State *CreatePlanningState() { return new State(); }
__attribute__((always_inline))
inline State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = CreatePlanningState();
    return *state;
}
thread_local PlanningReadScope *reading = nullptr;
struct Reach {
    PlanningDependency dependency;
    std::vector<std::pair<int, int>> moves;
    int source = -1, movement = -1;
    std::uint64_t used = 0;
};
std::map<CArmy *, Reach> reachCache;
std::size_t reachCells = 0;
struct Route {
    PlanningDependency dependency;
"######],
        after: r######"    size_t radiusCells = 0, rangeCells = 0;
};
__attribute__((noinline,cold))
State *CreatePlanningState() { return new State(); }
__attribute__((always_inline))
inline State &Cache() {
    // Static cache entries can be destroyed after other translation-unit statics.
    static State *state = CreatePlanningState();
    return *state;
}
struct Reach {
    PlanningDependency dependency;
    std::vector<std::pair<int, int>> moves;
    int source = -1, movement = -1;
    std::uint64_t used = 0;
};
std::map<CArmy *, Reach> reachCache;
std::size_t reachCells = 0;
struct Route {
    PlanningDependency dependency;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"        SetArmyIndex(army,id);
        state.stationed[id].push_back(army);
    }
}
}

size_t PlanningKeySlot(int key) {
    return key >= 0 ? static_cast<size_t>(key)*2 : static_cast<size_t>(-static_cast<std::int64_t>(key))*2-1;
}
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
"######],
        after: r######"        SetArmyIndex(army,id);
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
static PlanningReadScope *ThreadPlanningReader() { return static_cast<PlanningReadScope *>(pthread_getspecific(ReaderKey())); }
static void SetThreadPlanningReader(PlanningReadScope *reader) {
    if(pthread_setspecific(ReaderKey(),reader)!=0)std::abort();
}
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    // New keys commonly arrive consecutively; spare slots remain unobserved.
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
unsigned char PlanningApproachClass(int area,CCountry *country) {
    auto &state=Cache();
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||state.reindex||!state.pending.empty()||area<0||area>=state.count)
        return ReadApproachClass(PlanningArea(area),country);
    auto &row=state.approaches[country];
    if(row.empty())row.resize(state.count);
    auto &watch=row[area];
"######],
        after: r######"    // New keys commonly arrive consecutively; spare slots remain unobserved.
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
    for(std::size_t i=keysRead;i<keys.size();++i)if(keys[i].first==key)return i;
    return keys.size();
}
void PlanningDependency::RebuildKeyLookup() {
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

std::uint64_t PlanningEpoch() { return Cache().epoch; }
std::uint64_t PlanningWorldEpoch() { return Cache().worldEpoch; }
std::uint64_t PlanningStrategicRevision() { return Cache().strategicRevision; }
void WatchPlanningMovement(int area) { if (area >= 0) WatchPlanningKey(area * 3); }
void WatchPlanningArmyMovement(int area,int armyIndex) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchArmyMovement(area,armyIndex);
}
void WatchPlanningFutureArmyMovement(int area,int armyIndex) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchFutureArmyMovement(area,armyIndex);
}
void PlanningReadScope::WatchArmyMovement(int area,int armyIndex) {
    WatchMovementProfile(area,armyIndex,false);
}
void PlanningReadScope::WatchFutureArmyMovement(int area,int armyIndex) {
    WatchMovementProfile(area,armyIndex,true);
}
void PlanningReadScope::WatchFutureRoute(int area,int armyIndex) {
    WatchMovementProfile(area,armyIndex,2);
}
void PlanningReadScope::WatchMovementProfile(int area,int armyIndex,int mode) {
    if(area==movementArea&&armyIndex==movementIndex&&movementMode<=mode)return;
    auto &state=Cache();
    CArea *source=g_Scene.GetArea(area);
    CArmy *army=source&&armyIndex>=0&&armyIndex<source->armyCount?source->GetArmy(armyIndex):nullptr;
    if(!army||state.reindex||!state.pending.empty()) { WatchPlanningMovement(area);return; }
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
CArea *PlanningCombatStack(int area) {
    PlanningReadScope *const reader=CurrentPlanningReader();
    auto &state=Cache();
    if(!reader)return g_Scene.GetArea(area);
    if(state.reindex||!state.pending.empty()||area<0||area>=state.count)return PlanningArea(area);
    if(state.combatStacks.empty())state.combatStacks.resize(state.count);
    auto &watch=state.combatStacks[area];
    if(watch.key<0){watch.key=state.count*3+state.nextTransitKey++;watch.value=ReadCombatStackProfile(area);}
    reader->Watch(watch.key);reader->WatchRules();return g_Scene.GetArea(area);
}
CArea *PlanningArmySource(CArmy *army) {
    const int id=PlanningArmyArea(army);
    CArea *source=g_Scene.GetArea(id);
    if(source)WatchPlanningFutureArmyMovement(id,source->GetArmyIdx(army));
    return source;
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
bool PlanningReadScope::HasArmySpace(int area,CCountry *country,bool navy) {
    WatchTransit(area,country);
    auto &state=Cache();
    auto &watch=static_cast<TransitWatch *>(transitRows)[area].capacity[navy?1:0];
    if(watch.key<0)watch.key=state.count*3+state.nextTransitKey++;
    if(!watch.current){watch.value=AreaCanAcceptArmyKind(g_Scene.GetArea(area),navy);watch.current=true;}
    Watch(watch.key);return watch.value;
}
void WatchPlanningThreat(int area) { if (area >= 0) WatchPlanningKey(area * 3 + 2); }
unsigned char PlanningApproachClass(int area,CCountry *country) {
    auto &state=Cache();
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(!reader||state.reindex||!state.pending.empty()||area<0||area>=state.count)
        return ReadApproachClass(PlanningArea(area),country);
    auto &row=state.approaches[country];
    if(row.empty())row.resize(state.count);
    auto &watch=row[area];
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    auto &state = Cache();
    if (state.reindex) return;
    state.pending.insert(area);
    for(auto changes:state.changeSets)changes->areas.insert(area);
    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningRulesChanged() {
    InvalidatePlanningKey(-3);
    for(auto &entry:Cache().approaches)for(auto &watch:entry.second)watch.current=false;
}
void WatchPlanningRules() {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchRules();
}
void WatchPlanningObjective(int area) { if (area >= 0) WatchPlanningKey(-4 - area * 3); }
void PlanningObjectiveChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-4 - area * 3); }
}
void WatchPlanningDefense(int area) { if (area >= 0) WatchPlanningKey(-5 - area * 3); }
"######],
        after: r######"    auto &state = Cache();
    if (state.reindex) return;
    state.pending.insert(area);
    for(auto changes:state.changeSets)changes->areas.insert(area);
    if (movement) InvalidatePlanningKey(area * 3);
    InvalidatePlanningKey(area * 3 + 1);
}
void PlanningRulesChanged() {
    InvalidatePlanningKey(-3);
    for(auto &entry:Cache().approaches)for(auto &watch:entry.second)watch.current=false;
    for(auto &entry:Cache().transit)for(auto &watch:entry.second)
        for(auto &capacity:watch.capacity)capacity.current=false;
}
void WatchPlanningRules() {
    PlanningReadScope *const reader=CurrentPlanningReader();
    if(reader)reader->WatchRules();
}
void WatchPlanningObjective(int area) { if (area >= 0) WatchPlanningKey(-4 - area * 3); }
void PlanningObjectiveChanged(int area) {
    if (area >= 0) { ++Cache().strategicRevision; InvalidatePlanningKey(-4 - area * 3); }
}
void WatchPlanningDefense(int area) { if (area >= 0) WatchPlanningKey(-5 - area * 3); }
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
    state.approaches.clear();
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
        state.approaches.clear();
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
        for(auto &entry:state.approaches) {
            auto &watch=entry.second[id];
            if(watch.key<0)continue;
            const auto value=ReadApproachClass(g_Scene.GetArea(id),entry.first);
            if(watch.value!=value){watch.value=value;InvalidatePlanningKey(watch.key);}
        }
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
        InvalidatePlanningKey(future->second.key);Cache().futureArmyMovement.erase(future);
    }
    const auto geometry=Cache().futureRouteMovement.find(army);
    if(geometry!=Cache().futureRouteMovement.end()) {
        InvalidatePlanningKey(geometry->second.key);Cache().futureRouteMovement.erase(geometry);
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
    MAP_TIMING_SCOPE("ai-delta");
    auto &state = Cache();
    const int count = g_Scene.GetNumAreas(), round = g_GameManager.currentTurnNumMinusOne;
    const int diplomacy = GetDiplomacyRevision();
    if (state.count != count || state.diplomacy != diplomacy) InvalidatePlanningState();
    if(!state.reindex&&state.country!=country) {
        // Legacy turn hooks write movement/active/morale directly. Reconcile both
        // sides of the handoff before reusing world data from another country.
        if(state.country)for(int id:state.country->areaIdList)PlanningAreaChanged(id);
        if(country)for(int id:country->areaIdList)PlanningAreaChanged(id);
    }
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
    state.changed.assign(state.pending.begin(), state.pending.end());
    std::set<CArmy *> changedArmies;
    for (int id : state.changed) {
        IndexArea(id,&changedArmies);
        if(!state.combatStacks.empty()&&state.combatStacks[id].key>=0) {
            auto &watch=state.combatStacks[id];auto value=ReadCombatStackProfile(id);
            if(!(watch.value==value)){watch.value=std::move(value);InvalidatePlanningKey(watch.key);}
        }
        if(!state.areaCombat.empty()&&state.areaCombat[id].key>=0) {
            auto &watch=state.areaCombat[id];const auto value=ReadCombatAreaProfile(id);
            if(!(watch.value==value)){watch.value=value;InvalidatePlanningKey(watch.key);}
        }
        for(auto &entry:state.approaches) {
            auto &watch=entry.second[id];
            if(watch.key<0)continue;
            const auto value=ReadApproachClass(g_Scene.GetArea(id),entry.first);
            if(watch.value!=value){watch.value=value;InvalidatePlanningKey(watch.key);}
        }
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
            for(int kind=0;kind<2;++kind) {
                auto &capacity=watch.capacity[kind];
                if(capacity.key<0)continue;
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
            if(!(watched->second.value==value)) { watched->second.value=value;InvalidatePlanningKey(watched->second.key); }
        }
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.cpp",
        before: &[r######"    // and costs, reused only while its recorded inputs remain valid.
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

const std::vector<RouteNode> &PlanningRoutes(int sourceId, int armyIndex) {
    static const std::vector<RouteNode> empty;
    CArea *source = g_Scene.GetArea(sourceId);
    CArmy *army = source ? source->GetArmy(armyIndex) : nullptr;
    if (!army || !army->active || army->movement <= 0) return empty;
    auto found = routes.find(army);
    if (found == routes.end()) {
        while (!routeAges.empty() && (routes.size() >= 4096 || routeCells >= 262144)) {
"######],
        after: r######"    // and costs, reused only while its recorded inputs remain valid.
    const auto &moves=PlanningReachableMoves(source,armyIndex);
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
    auto found = routes.find(army);
    if (found == routes.end()) {
        while (!routeAges.empty() && (routes.size() >= 4096 || routeCells >= 262144)) {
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
    PlanningDependency() = default;
    ~PlanningDependency();
    PlanningDependency(const PlanningDependency &) = delete;
    PlanningDependency &operator=(const PlanningDependency &) = delete;
    bool Valid() const;
    void Clear();
    // Callback context must remain valid through Clear() and destruction.
    void OnInvalidate(void (*callback)(void *),void *context) { invalidated=callback; invalidationContext=context; }
private:
    friend class PlanningReadScope;
    friend void WatchPlanningKey(int);
    friend void InvalidatePlanningKey(int);
    std::vector<std::pair<int,std::size_t>> keys;
    std::vector<std::pair<PlanningDependency *,std::size_t>> parents, children;
    std::size_t keysRead=0;
    void BeginRead();
    void TrimKeys(std::size_t keep);
    std::uint64_t readerStamp = 0;
    void Invalidate();
    void AttachToReader() const;
    std::uint64_t epoch = 0;
    bool valid = false;
    void (*invalidated)(void *) = nullptr;
    void *invalidationContext = nullptr;
};

class PlanningReadScope {
public:
    explicit PlanningReadScope(PlanningDependency &dependency);
    ~PlanningReadScope();
    PlanningReadScope(const PlanningReadScope &) = delete;
    PlanningReadScope &operator=(const PlanningReadScope &) = delete;
    void Watch(int key);
    // Transit expansion asks for the same rules key at every visited edge.
    void WatchRules() { if(!rulesWatched) { Watch(-3);rulesWatched=true; } }
    void WatchArmyMovement(int area, int armyIndex);
    void WatchTransit(int area, CCountry *country);
private:
    friend void WatchPlanningKey(int);
    friend class PlanningDependency;
    PlanningDependency &dependency;
    PlanningReadScope *previous;
    std::uint64_t readId;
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
    bool CanMoveTo(int from, int target, bool transit = false);
    // Reuse the exact cost already read during adjacency expansion. Retain the
    // public adjacency predicate so a customized traversal rule still applies.
    bool CanMoveToAdjacent(int from, int target, int entryCost, bool transit = false);
    bool CanStopAt(int target);
    bool CanTransitThrough(int target);
private:
    bool CanEnterAdjacent(int from, int target, int entryCost, bool transit);
    PlanningReadScope *reader;
    CArea *source;
    CArmy *army = nullptr;
    CCountry *attacker = nullptr;
    bool ready = false, future, navy = false, sailor = false;
    bool diplomacy = false, aiControlled = false, aiTransport = false;
    bool seaBudgetReady = false;
    int budget = 0, seaBudget = 0, sourceId;
};

"######],
        after: r######"#include <vector>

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

class PlanningReadScope {
public:
    explicit PlanningReadScope(PlanningDependency &dependency);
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
    void *transitRows=nullptr;
    std::uint64_t transitEpoch=0;
};

PlanningReadScope *CurrentPlanningReader();

// Reuse only inside one synchronous search, while units and diplomacy are fixed.
class PlanningMoveContext {
public:
    PlanningMoveContext(int armyArea, int armyIndex, bool futureTurn = true, bool geometryOnly = false);
    bool CanMoveTo(int from, int target, bool transit = false);
    // Reuse the exact cost already read during adjacency expansion. Retain the
    // public adjacency predicate so a customized traversal rule still applies.
    bool CanMoveToAdjacent(int from, int target, int entryCost, bool transit = false);
    bool CanStopAt(int target);
    bool CanTransitThrough(int target);
private:
    bool CanEnterAdjacent(int from, int target, int entryCost, bool transit);
    bool ComputeCanStopAt(int target);
    bool ComputeCanTransitThrough(int target);
    struct Destination {
        int area=-1;
        unsigned char known=0;
        bool stop=false,transit=false;
    };
    Destination destinations[256];
    Destination &DestinationFor(int target) {
        auto &entry=destinations[static_cast<unsigned int>(target)&255];
        if(entry.area!=target){entry.area=target;entry.known=0;}
        return entry;
    }
    PlanningReadScope *reader;
    CArea *source;
    CArmy *army = nullptr;
    CCountry *attacker = nullptr;
    bool ready = false, future, navy = false, sailor = false;
    bool diplomacy = false, aiControlled = false, aiTransport = false;
    bool seaBudgetReady = false;
    int budget = 0, seaBudget = 0, sourceId;
};

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlanningCache.h",
        before: &[r######"void WatchPlanningRules();
void WatchPlanningObjective(int area);
void PlanningObjectiveChanged(int area);
void WatchPlanningDefense(int area);
void PlanningDefenseChanged(int area);
void WatchPlanningInitialDefense(int area);
void PlanningInitialDefenseChanged(int area);
void WatchPlanningMovement(int area);
// Movement-only dependencies do not replace source-area dependencies for unit values.
void WatchPlanningArmyMovement(int area, int armyIndex);
void WatchPlanningTransit(int area, CCountry *country);
// Bits 1/2 describe land passability/enemy seeds for allied advance distance fields.
unsigned char PlanningApproachClass(int area, CCountry *country);
void WatchPlanningProjection(int area);
void WatchPlanningThreat(int area);
void WatchPlanningPressure(int area);
void PlanningContactsChanged(int area);
void PlanningThreatChanged(int area);
void WatchPlanningGoals();
void WatchPlanningBudget();
CArea *PlanningArea(int id);
int PlanningArmyArea(CArmy *army);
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
std::vector<int> PlanningGraphRange(int position, int lowest, int highest);
const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex);
bool PlanningCanMove(int source, int target, int armyIndex);
"######],
        after: r######"void WatchPlanningRules();
void WatchPlanningObjective(int area);
void PlanningObjectiveChanged(int area);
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
void PlanningThreatChanged(int area);
void WatchPlanningGoals();
void WatchPlanningBudget();
CArea *PlanningArea(int id);
int PlanningArmyArea(CArmy *army);
// Borrow only for the immediate lookup; identity edits/removal retain ownership.
const std::string *PlanningArmyIdentity(const CArmy *army);
bool PlanningScopeActive();
std::uint64_t PlanningEpoch();
// World-only inputs may survive country changes; reset at each round or rule reload.
std::uint64_t PlanningWorldEpoch();
std::uint64_t PlanningStrategicRevision();
const std::vector<int> &PlanningChangedAreas();
const std::vector<CArmy *> &PlanningChangedArmies();
const std::map<CArmy *, int> &PlanningArmies();
// Sorted unique locations from the same roster; borrow until an index mutation.
const std::vector<int> &PlanningOccupiedAreas();
std::vector<int> PlanningRadiusAreas(int position, float radius);
std::vector<int> PlanningGraphRange(int position, int lowest, int highest);
const std::vector<std::pair<int, int>> &PlanningReachableMoves(int area, int armyIndex);
bool PlanningCanMove(int source, int target, int armyIndex);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        for(const auto &entry:PlanningArmies())RefreshLiveIdentity(entry.first,true);
    } else for(CArmy *army:PlanningChangedArmies()) {
        // Removed addresses remain in the delta so their IDs can be removed;
        // consult the live index before reading any unit data.
        RefreshLiveIdentity(army,PlanningArmyArea(army)>=0);
    }
}
std::vector<int> pledgedPower;
std::vector<std::vector<CArmy *>> areaThreatArmies;
std::map<CArmy *, std::vector<int>> enemyReach;
std::map<int, int> captureRelief;
unsigned int nextIdentity = 0;
struct ReachForecast {
    PlanningDependency dependency;
    std::vector<ContactState> seeds;
    std::vector<std::pair<int, bool>> targets;
    struct Contact {
        int position, movement, hp; bool occupy, moveOnly;
        int capturePosition = -1, captureMovement = 0, captureHp = 0;
        Contact(int position,int movement,int hp,bool occupy,bool moveOnly)
            :position(position),movement(movement),hp(hp),occupy(occupy),moveOnly(moveOnly){}
    };
    std::vector<std::pair<int, Contact>> contacts;
    const Contact *FindContact(int key) const {
"######],
        after: r######"        for(const auto &entry:PlanningArmies())RefreshLiveIdentity(entry.first,true);
    } else for(CArmy *army:PlanningChangedArmies()) {
        // Removed addresses remain in the delta so their IDs can be removed;
        // consult the live index before reading any unit data.
        RefreshLiveIdentity(army,PlanningArmyArea(army)>=0);
    }
}
std::vector<int> pledgedPower;
std::vector<std::vector<CArmy *>> areaThreatArmies;
std::map<CArmy *, std::vector<int>> enemyReach;
struct CaptureRelief { PlanningDependency dependency;int value=0; };
std::map<int,CaptureRelief> captureRelief;
unsigned int nextIdentity = 0;
struct ReachForecast {
    PlanningDependency dependency{true};
    std::vector<ContactState> seeds;
    std::vector<std::pair<int, bool>> targets;
    struct Contact {
        int position, movement, hp; bool occupy, moveOnly;
        int capturePosition = -1, captureMovement = 0, captureHp = 0;
        Contact(int position,int movement,int hp,bool occupy,bool moveOnly)
            :position(position),movement(movement),hp(hp),occupy(occupy),moveOnly(moveOnly){}
    };
    std::vector<std::pair<int, Contact>> contacts;
    const Contact *FindContact(int key) const {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"}
void ForecastInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyForecasts().insert(static_cast<CArmy *>(army));
}
PlanningDependency forecastRosterRules;
struct AppliedForecast {
    ArmyForecast *forecast=nullptr;
    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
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
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
        values.swap(threats);contacts.swap(threatContacts);armies.swap(areaThreatArmies);
        owners.swap(forecastOwners);reach.swap(enemyReach);applied.swap(appliedForecasts);
        changed.swap(changedThreats);
    }
};
ThreatLayer ordinaryThreats;

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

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
"######],
        after: r######"}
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
}

ThreatContact ResolveThreatContact(const ContactState &contact) {
    ThreatContact result{g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
        std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)};
    if(std::get<7>(contact)>=0)result.capturePosition=g_Scene.GetArea(std::get<7>(contact));
    result.captureMovement=std::get<8>(contact);result.captureHp=std::get<9>(contact);
    return result;
}

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

void RemoveForecast(CArmy *army, AppliedForecast &forecast) {
    forecast.footprint.Clear();forecast.footprintReady=false;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    for(const auto &part:applied.contributions) {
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
        ContactState contact{army,reach.source,-1,0,0,false,false,-1,0,0};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
"######],
        after: r######"    for(const auto &part:applied.contributions) {
        while(next<forecast.contributions.size()&&forecast.contributions[next].key<part.key)++next;
        if(next<forecast.contributions.size()&&forecast.contributions[next].key==part.key)continue;
        auto &owners=forecastOwners[part.key];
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"                value.capturePosition,value.captureMovement,value.captureHp};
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

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
    int result = 0;
    if (area) for (int i = 0; i < area->armyCount; ++i) result = AddPower(result, ArmyPower(area->GetArmy(i)));
    return result;
"######],
        after: r######"                value.capturePosition,value.captureMovement,value.captureHp};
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
    int result = 0;
    if (area) for (int i = 0; i < area->armyCount; ++i) result = AddPower(result, ArmyPower(area->GetArmy(i)));
    return result;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    CCountry *owner=army&&army->country?army->country:source->country;
    const int budget=army&&army->basicAbilities?TurnMovement(army,source):0;
    if(!army||!army->basicAbilities||army->hp<=0||budget<=0||
       IsConquestScenarioArmyMovementBlocked(army,source->id)||!owner||owner->defeated||
       !CanCountryInitiateAttack(owner,country,IsDiplomacyAiControlled(owner))) {
        // An immobilized or otherwise ineligible enemy must also withdraw its
"######],
        after: r######"    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

int ForecastTargetWeight(CCountry *country,CArea *source,CArmy *army,CArea *area,CArea *position) {
    if(area->armyCount==0) {
        PlanningCombatStack(area->id);
        return std::max(20,240+Importance(country,area));
    }
    struct Weight {PlanningDependency dependency;int value=0;};
    using Key=std::tuple<CArmy *,int,int>;
    static std::map<Key,Weight> weights;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){weights.clear();epoch=PlanningEpoch();}
    const Key key{army,area->id,position->id};
    auto found=weights.find(key);
    if(found==weights.end()) {
        if(weights.size()>=16384)weights.erase(weights.begin());
        found=weights.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    auto &cached=found->second;if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);PlanningCombatStack(area->id);
    PlanningArmySource(army);WatchPlanningCombatArmy(army);WatchPlanningRules();
    int weight=80+Importance(country,area)+(area->armyCount==0?160:0);
    if(area->armyCount>0) {
        CArmy *defender=area->GetArmy(0);
        const auto battle=ForecastCombat(source,position,army,area,defender,army->hp,defender->hp);
        const long long gain=UnitStrategicValue(defender)*static_cast<long long>(std::min(defender->hp,battle.damage))/std::max(1,defender->GetMaxStrength());
        const long long loss=UnitStrategicValue(army)*static_cast<long long>(std::min(army->hp,battle.counter))/std::max(1,army->GetMaxStrength());
        weight+=static_cast<int>(std::max(-60LL,std::min(1200LL,(gain-loss)*3)))+static_cast<int>(battle.killChance*UnitStrategicValue(defender));
    }
    return cached.value=std::max(20,weight);
}

void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    CCountry *owner=army&&army->country?army->country:source->country;
    const int budget=army&&army->basicAbilities?TurnMovement(army,source):0;
    if(!army||!army->basicAbilities||army->hp<=0||budget<=0||
       IsConquestScenarioArmyMovementBlocked(army,source->id)||!owner||owner->defeated||
       !CanCountryInitiateAttack(owner,country,IsDiplomacyAiControlled(owner))) {
        // An immobilized or otherwise ineligible enemy must also withdraw its
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    }
    if(!breachSeeds.count(army)) {
        const auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end()&&known->second.appliedRevision[ordinaryForecastPass?1:0]==known->second.revision&&
           known->second.dependency.Valid())return;
    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breachSeeds.count(army)?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = ReachFor(army);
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
    projection.contributions.clear();
    PlanningArea(source->id);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    WatchPlanningArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true);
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
        if(scratch.contactSeen[key]==generation) {
            auto &previous=reach.contacts[scratch.contactIndex[key]].second;
            contact.capturePosition=previous.capturePosition;
"######],
        after: r######"    }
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
    projection.contributions.clear();
    PlanningArmySource(army);WatchPlanningCombatArmy(army);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    if(geometryOnly)reachRead.WatchFutureRoute(source->id,index);
    else WatchPlanningFutureArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true,geometryOnly);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    struct Scratch {
        std::vector<int> remaining,health,targetIndex,contactIndex,attackRange;
        std::vector<unsigned int> visited,affected,contactSeen,occupancySeen;
        std::vector<unsigned char> occupancyAllowed;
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
    scratch.occupancySeen.resize(count,0);scratch.occupancyAllowed.resize(count);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0);
        std::fill(scratch.contactSeen.begin(),scratch.contactSeen.end(),0);generation = 1;
        std::fill(scratch.occupancySeen.begin(),scratch.occupancySeen.end(),0);
    }
    // Contacts are updated in queue order. Index the temporary rows directly,
    // then restore key order once, before any consumer reads the finished reach.
    auto findContact=[&](int key)->const ReachForecast::Contact * {
        return scratch.contactSeen[key]==generation?&reach.contacts[scratch.contactIndex[key]].second:nullptr;
    };
    auto setContact=[&](int key,ReachForecast::Contact contact) {
        if(scratch.contactSeen[key]==generation) {
            auto &previous=reach.contacts[scratch.contactIndex[key]].second;
            contact.capturePosition=previous.capturePosition;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        const int key = horizon * count + id;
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
        const bool transitOnly=current!=source->id&&movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
        if (current != source->id&&!transitOnly) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0&&!transitOnly) {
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
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()||transitOnly?std::vector<int>{}:PlanningAttackRange(owner,army,position);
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
"######],
        after: r######"        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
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
            CArea *target=g_Scene.GetArea(targetId);WatchPlanningProjection(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=findContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                setContact(key,{current,left,projectedHp,occupy,false});
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"            for(int target:attackRange)mark(target,false);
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
                setCapture(key,current,entryBudget,projectedHp,entryCost);
            }
            // Keep the occupation/contact updates above even for a dominated
            // movement route; they are independently used by combat prediction.
            const int key = (horizon * 2 + breached) * count + next;
            if(visited[key]==generation&&remaining[key]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(current,next,entryCost,true)) continue;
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
"######],
        after: r######"            for(int target:attackRange)mark(target,false);
        }
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            const int entryCost=GetArmyTransitionMovementCost(army,current,next);
            if(entryCost>left)continue;
            CArea *target = g_Scene.GetArea(next);
            WatchPlanningProjection(next);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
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
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            std::vector<ContactState> contacts;
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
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
"######],
        after: r######"        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
    ApplyForecast(army,projection,reach);
}

struct ThreatSnapshot {
    Threat value;
    std::vector<ContactState> contacts, nextContacts;
};
using ThreatSnapshots=std::map<int,ThreatSnapshot>;

void UpdateThreats(int count,ThreatSnapshots *previous=nullptr) {
    for (int id : changedThreats) {
        if(previous) {
            auto saved=previous->emplace(id,ThreatSnapshot{});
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
                strongest = std::max(strongest, part.power);
                likely = AddPower(likely, part.likely); capture |= part.capture;
                if (round == 0) areaThreatArmies[id].push_back(owner.army);
            }
        }
    }
    changedThreats.clear();
}

void PublishThreatChanges(int count,const ThreatSnapshots &snapshots) {
    for(const auto &saved:snapshots) {
        const int id=saved.first;
        const auto &previous=saved.second.value;
        const auto &next = threats[id];
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    if(target->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)return 0;
    if(killed&&defendersRemain&&ability->retainMovementOnKill)return budget;
    return std::max(0,budget-std::max(1,ability->attackCost));
}

namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
    for(int i=0;i<area->armyCount;++i)result.emplace_back(area->GetArmy(i));
    return result;
}

std::map<int,std::pair<int,int>> airborneCoverage;

void RefreshAirborneThreats(CCountry *country) {
"######],
        after: r######"    if(target->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)return 0;
    if(killed&&defendersRemain&&ability->retainMovementOnKill)return budget;
    return std::max(0,budget-std::max(1,ability->attackCost));
}

namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
    const DefenseKey *key=nullptr;
    CachedDefense *older=nullptr,*newer=nullptr;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;
CachedDefense *oldestDefense=nullptr,*newestDefense=nullptr;
std::uint64_t defenseForecastEpoch=0;

void ClearDefenseForecasts() {
    oldestDefense=newestDefense=nullptr;defenseForecastCache.clear();
}
void TouchDefenseForecast(CachedDefense &entry) {
    if(newestDefense==&entry)return;
    if(entry.older)entry.older->newer=entry.newer;
    else if(oldestDefense==&entry)oldestDefense=entry.newer;
    if(entry.newer)entry.newer->older=entry.older;
    entry.older=newestDefense;entry.newer=nullptr;
    if(newestDefense)newestDefense->newer=&entry;else oldestDefense=&entry;
    newestDefense=&entry;
}

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
    for(int i=0;i<area->armyCount;++i)result.emplace_back(area->GetArmy(i));
    return result;
}

std::map<int,std::pair<int,int>> airborneCoverage;

void RefreshAirborneThreats(CCountry *country) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"}

bool AirborneThreat(CArea *area,int removedSource=-1) {
    WatchPlanningThreat(area->id);PlanningArea(area->id);
    const auto coverage=airborneCoverage.find(area->id);
    return area->country==planningCountry&&area->info.enable&&!area->info.sea&&
        !area->armyDrafting&&GetAreaUnitCapacity(area->id)>0&&coverage!=airborneCoverage.end()&&
        (coverage->second.first!=removedSource||coverage->second.second>=0);
}

DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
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
            if(front()<0)break;
            if(contact.moveOnly||state.movement<=0)continue;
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
"######],
        after: r######"}

bool AirborneThreat(CArea *area,int removedSource=-1) {
    WatchPlanningThreat(area->id);PlanningArea(area->id);
    const auto coverage=airborneCoverage.find(area->id);
    return area->country==planningCountry&&area->info.enable&&!area->info.sea&&
        !area->armyDrafting&&GetAreaUnitCapacity(area->id)>0&&coverage!=airborneCoverage.end()&&
        (coverage->second.first!=removedSource||coverage->second.second>=0);
}

DefenseForecast ForecastAssault(CArea *area, const std::vector<DefenseUnit> &inputGuards, int turns,
                               int removedSource, std::vector<ThreatContact> *breakthrough=nullptr) {
    MAP_TIMING_SCOPE("ai-defense-assault");
    struct Attacker {
        ThreatContact contact;int hp,movement;bool used=false,withdrawn=false;
        int firePriority=0;std::pair<int,int> sourceOrder;
        explicit Attacker(const ThreatContact &contact):contact(contact),hp(contact.hp),movement(contact.movement){}
    };
    struct Scratch {
        bool active=false;
        std::vector<DefenseUnit> guards;
        std::vector<int> hp;
        std::vector<Attacker> attackers;
        std::vector<CArmy *> candidates;
        std::vector<Attacker *> order;
        std::vector<std::pair<int,int>> arrivals;
    };
    static thread_local Scratch shared;
    Scratch nested;
    auto &scratch=shared.active?nested:shared;scratch.active=true;
    struct Release {
        Scratch &s;
        ~Release() {
            s.active=false;
            if(s.guards.capacity()>4096)std::vector<DefenseUnit>().swap(s.guards);
            if(s.hp.capacity()>4096)std::vector<int>().swap(s.hp);
            if(s.attackers.capacity()>4096)std::vector<Attacker>().swap(s.attackers);
            if(s.candidates.capacity()>4096)std::vector<CArmy *>().swap(s.candidates);
            if(s.order.capacity()>4096)std::vector<Attacker *>().swap(s.order);
            if(s.arrivals.capacity()>4096)std::vector<std::pair<int,int>>().swap(s.arrivals);
        }
    } release{scratch};
    auto &guards=scratch.guards;guards=inputGuards;
    auto &hp=scratch.hp;hp.clear();hp.reserve(guards.size());
    auto &attackers=scratch.attackers;attackers.clear();
    auto &order=scratch.order;auto &candidates=scratch.candidates;
    PlanningCombatStack(area->id);
    for (const auto &guard : guards) WatchPlanningCombatArmy(guard.army);
    // Move-in inserts at the front. Later arrivals precede survivors from the
    // earlier wave, while stationary units retain their actual stack order.
    std::reverse(guards.begin(),guards.end());
    std::stable_sort(guards.begin(),guards.end(),[&](const DefenseUnit &a,const DefenseUnit &b){
        if(a.arrival!=b.arrival)return a.arrival>b.arrival;
        const int x=area->GetArmyIdx(a.army),y=area->GetArmyIdx(b.army);
        if((x>=0)!=(y>=0))return x<0;
        return x>=0&&y>=0&&x<y;
    });
    for(const auto &guard:guards)hp.push_back(guard.hp<0?guard.army->hp:guard.hp);
    auto locate=[&](CArmy *army) {
        return std::lower_bound(attackers.begin(),attackers.end(),army,
            [](const Attacker &entry,CArmy *unit){return std::less<CArmy *>()(entry.contact.army,unit);});
    };
    for(int round=0;round<turns;++round) {
        if(round)for(size_t j=0;j<guards.size();++j)if(hp[j]>0&&guards[j].arrival<round)
            hp[j]=std::min(guards[j].army->GetMaxStrength(),hp[j]+CombatRecovery(guards[j].army));
        const auto &contacts=ReadThreatContacts(area->id,round);
        candidates.clear();order.clear();
        for(const auto &savedContact:contacts) {
            if(std::get<2>(savedContact)<0)continue;
            const auto contact=ResolveThreatContact(savedContact);
            if(contact.source->id==removedSource)continue;
            PlanningCombatStack(contact.source->id);
            PlanningCombatStack(contact.position->id);
            auto found=locate(contact.army);
            if(found==attackers.end()||found->contact.army!=contact.army) {
                Attacker state(contact);
                found=attackers.insert(found,state);
            } else {
                auto &state=*found;
                if(state.hp<=0||state.withdrawn)continue;
                state.hp=std::min(contact.army->GetMaxStrength(),state.hp+CombatRecovery(contact.army));
                // A unit which fired in wave one cannot also take an independent full-movement route.
                if(state.used)state.movement=TurnMovement(contact.army,state.contact.position);
                else {state.contact=contact;state.movement=contact.movement;state.hp=std::min(state.hp,contact.hp);}
            }
            candidates.push_back(contact.army);
        }
        // Finish inserting before retaining pointers. Keep the contact order for
        // stable ties, then use direct references throughout this assault wave.
        for(CArmy *army:candidates)order.push_back(&*locate(army));
        auto front=[&](){
            for(size_t j=0;j<guards.size();++j)if(guards[j].arrival<=round&&hp[j]>0)return static_cast<int>(j);
            return -1;
        };
        const int first=front();
        for(auto entry:order) {
            auto &state=*entry;CArmy *army=state.contact.army;
            state.firePriority=0;
            state.sourceOrder={state.contact.source->id,state.contact.source->GetArmyIdx(army)};
            if(first>=0&&!state.contact.moveOnly) {
                const auto hit=ForecastCombat(state.contact.source,state.contact.position,army,area,
                    guards[first].army,state.hp,hp[first]);
                state.firePriority=hit.damage*100/std::max(1,hit.counter+10);
            }
        }
        std::stable_sort(order.begin(),order.end(),[&](const Attacker *a,const Attacker *b){
            const auto &left=*a,&right=*b;
            if(left.firePriority!=right.firePriority)return left.firePriority>right.firePriority;
            return left.sourceOrder<right.sourceOrder;
        });
        long long initial=0;
        for(auto entry:order)initial+=ArmyPower(entry->contact.army)*static_cast<long long>(std::max(1,entry->movement));
        CArmy *capturer=nullptr;
        auto &arrivals=scratch.arrivals;arrivals.clear();
        auto arrivalCount=[&](int id)->int & {
            auto found=std::lower_bound(arrivals.begin(),arrivals.end(),id,
                [](const std::pair<int,int> &entry,int key){return entry.first<key;});
            if(found==arrivals.end()||found->first!=id)found=arrivals.insert(found,{id,0});
            return found->second;
        };
        for(auto entry:order) {
            auto &state=*entry;const auto &contact=state.contact;CArmy *army=contact.army;
            if(front()<0)break;
            if(contact.moveOnly||state.movement<=0)continue;
            const bool moving=contact.position!=contact.source;
            if(moving) {
                // A projected captured barrier has lost its old defenders; other
                // staging tiles retain their real occupied slots.
                const int occupied=contact.position->country==planningCountry?0:GetAreaOccupiedUnitCount(contact.position);
                const int free=std::max(0,GetAreaUnitCapacity(contact.position->id)-occupied);
                if(arrivalCount(contact.position->id)>=free){state.movement=0;continue;}
                ++arrivalCount(contact.position->id);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"                }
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
        auto captureMove=[&](Attacker &state,int &left,int &health) {
            const auto &contact=state.contact;CArmy *army=contact.army;
            if(state.hp<=0||state.withdrawn||!contact.occupy)return false;
            CArea *position=contact.position;left=state.movement;health=state.hp;
            // Firing and walking are alternative routes, not interchangeable
            // movement budgets. A unit that fired must stay on its spent route.
            if(!state.used&&contact.capturePosition) {
                position=contact.capturePosition;left=contact.captureMovement;health=contact.captureHp;
            }
            const bool landing=army->IsTransport()&&position==contact.source&&health>army->GetMaxStrength()/2;
            if(!landing&&!g_Scene.CheckAdjacent(position->id,area->id))return false;
            if(!landing&&!position->info.sea&&area->info.sea&&!army->IsNavy()&&
               !army->basicAbilities->CanSailWithoutTransport())left=std::min(left,TurnMovement(army,area));
            left-=landing?1:GetArmyTransitionMovementCost(army,position->id,area->id);
            return health>0&&left>=0;
        };
        if(front()<0&&!capturer)for(CArmy *army:order) {
            auto &state=attackers.at(army);int left=0,health=0;
            if(!captureMove(state,left,health))continue;
            state.movement=left;state.hp=health;capturer=army;break;
        }
        if(!capturer&&front()<0&&AirborneThreat(area,removedSource)) {
            DefenseForecast result;result.fall=round+1;result.danger=round==0?512:192;
            return result;
        }
        if(capturer) {
            long long remaining=0;
            for(CArmy *army:order) {
                const auto &state=attackers.at(army);
                if(state.hp<=0||state.withdrawn)continue;
                remaining+=ArmyPower(army)*static_cast<long long>(state.hp)*std::max(0,state.movement)/std::max(1,army->hp);
                if(breakthrough&&state.contact.occupy) {
                    // Only the capturing country can continue through its new
                    // occupied tile. Allies cannot share that same breach route.
                    if(army->country!=capturer->country)continue;
                    int left=state.movement,health=state.hp;
                    if(army!=capturer) {
                        if(army->IsTransport()||!captureMove(attackers.at(army),left,health))continue;
                    }
                    if(left>=0)breakthrough->emplace_back(state.contact.source,area,army,left,health,true);
                }
            }
            DefenseForecast result;result.fall=round+1;
            // Delaying occupation by a whole enemy turn is useful even when both
            // assaults use their last movement. Keep that benefit in the risk scale.
            const int urgency=round==0?512:192;
            result.danger=urgency+static_cast<int>(urgency*std::min(initial,remaining)/std::max(1LL,initial));
            return result;
"######],
        after: r######"                }
                hp[j]=std::max(0,hp[j]-damage);
                const bool killed=hp[j]==0;
                if(damage>0&&CanArmyRetreatFrom(area,defender))hp[j]=0;
                state.movement=CombatMovementAfterAttack(army,area,state.movement,killed,front()>=0);
                if(killed&&state.hp>0&&front()<0&&contact.occupy&&!ability->UsesAirstrikeAttack()&&
                    ability->stackSplashFalloff<=0&&contact.position->info.sea==area->info.sea)capturer=army;
                if(hit.counter>0&&CanArmyRetreatFrom(contact.position,army))state.withdrawn=true;
                if(capturer)break;
            }
            if(moving&&(state.hp<=0||state.withdrawn||capturer==army))--arrivalCount(contact.position->id);
            if(capturer)break;
        }
        auto captureMove=[&](Attacker &state,int &left,int &health) {
            const auto &contact=state.contact;CArmy *army=contact.army;
            if(state.hp<=0||state.withdrawn||!contact.occupy)return false;
            CArea *position=contact.position;left=state.movement;health=state.hp;
            // Firing and walking are alternative routes, not interchangeable
            // movement budgets. A unit that fired must stay on its spent route.
            if(!state.used&&contact.capturePosition) {
                position=contact.capturePosition;left=contact.captureMovement;health=contact.captureHp;
            }
            const bool landing=army->IsTransport()&&position==contact.source&&health>army->GetMaxStrength()/2;
            if(!landing&&!g_Scene.CheckAdjacent(position->id,area->id))return false;
            if(!landing&&!position->info.sea&&area->info.sea&&!army->IsNavy()&&
               !army->basicAbilities->CanSailWithoutTransport())left=std::min(left,TurnMovement(army,area));
            left-=landing?1:GetArmyTransitionMovementCost(army,position->id,area->id);
            return health>0&&left>=0;
        };
        if(front()<0&&!capturer)for(auto entry:order) {
            auto &state=*entry;CArmy *army=state.contact.army;int left=0,health=0;
            if(!captureMove(state,left,health))continue;
            state.movement=left;state.hp=health;capturer=army;break;
        }
        if(!capturer&&front()<0&&AirborneThreat(area,removedSource)) {
            DefenseForecast result;result.fall=round+1;result.danger=round==0?512:192;
            return result;
        }
        if(capturer) {
            long long remaining=0;
            for(auto entry:order) {
                const auto &state=*entry;CArmy *army=state.contact.army;
                if(state.hp<=0||state.withdrawn)continue;
                remaining+=ArmyPower(army)*static_cast<long long>(state.hp)*std::max(0,state.movement)/std::max(1,army->hp);
                if(breakthrough&&state.contact.occupy) {
                    // Only the capturing country can continue through its new
                    // occupied tile. Allies cannot share that same breach route.
                    if(army->country!=capturer->country)continue;
                    int left=state.movement,health=state.hp;
                    if(army!=capturer) {
                        if(army->IsTransport()||!captureMove(*entry,left,health))continue;
                    }
                    if(left>=0)breakthrough->emplace_back(state.contact.source,area,army,left,health,true);
                }
            }
            DefenseForecast result;result.fall=round+1;
            // Delaying occupation by a whole enemy turn is useful even when both
            // assaults use their last movement. Keep that benefit in the risk scale.
            const int urgency=round==0?512:192;
            result.danger=urgency+static_cast<int>(urgency*std::min(initial,remaining)/std::max(1LL,initial));
            return result;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    if(changed) {
        auto selected=powers.begin();std::advance(selected,powers.size()/3);
        ordinary=powers.empty()?120:std::max(1,*selected);
    }
    return ordinary;
}
}

DefenseForecast AssessDefense(CArea *area,const std::vector<DefenseUnit> &guards,int turns,int removedSource) {
    if(turns<=0)return {};
    std::vector<std::tuple<CArmy *,int,int>> roster;
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,roster};
    auto found=defenseForecastCache.find(key);
    if(found==defenseForecastCache.end()) {
        if(defenseForecastCache.size()>=4096)defenseForecastCache.erase(defenseForecastCache.begin());
        found=defenseForecastCache.emplace(std::piecewise_construct,std::forward_as_tuple(std::move(key)),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();
    cached.value=ForecastAssault(area,guards,turns,removedSource);
    return cached.value;
}

// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
"######],
        after: r######"    if(changed) {
        auto selected=powers.begin();std::advance(selected,powers.size()/3);
        ordinary=powers.empty()?120:std::max(1,*selected);
    }
    return ordinary;
}
}

DefenseForecast AssessDefense(CArea *area,const std::vector<DefenseUnit> &guards,int turns,int removedSource) {
    if(turns<=0)return {};
    for(const auto &guard:guards)if(PlanningArmyArea(guard.army)<0)
        return ForecastAssault(area,guards,turns,removedSource);
    if(ReadThreatContacts(area->id,0).empty()&&(turns==1||ReadThreatContacts(area->id,1).empty())&&
       !AirborneThreat(area,removedSource)) {
        WatchPlanningRules();return {};
    }
    if(defenseForecastEpoch!=PlanningEpoch()) {
        ClearDefenseForecasts();defenseForecastEpoch=PlanningEpoch();
    }
    std::vector<std::tuple<CArmy *,int,int>> roster;
    roster.reserve(guards.size());
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,std::move(roster)};
    auto found=defenseForecastCache.find(key);
    if(found==defenseForecastCache.end()) {
        if(defenseForecastCache.size()>=4096) {
            auto expired=oldestDefense;oldestDefense=expired->newer;oldestDefense->older=nullptr;
            defenseForecastCache.erase(*expired->key);
        }
        found=defenseForecastCache.emplace(std::piecewise_construct,std::forward_as_tuple(std::move(key)),std::tuple<>()).first;
        found->second.key=&found->first;
    }
    auto &cached=found->second;
    TouchDefenseForecast(cached);
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();
    cached.value=ForecastAssault(area,guards,turns,removedSource);
    return cached.value;
}

// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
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

void BeginStrategicPlanning(CCountry *country) {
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
    RefreshAirborneThreats(country);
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
"######],
        after: r######"    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats.Clear();
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); ClearDefenseForecasts();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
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
        }
    } else {
        std::set<int> values;
        for (int id : PlanningChangedAreas()) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    for(int layer=0;layer<2;++layer) {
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
"######],
        after: r######"    for(int layer=0;layer<2;++layer) {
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
        const auto survivors=ForecastBreachSeeds(area);
        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    pendingForecasts.insert(previousBreaches.begin(),previousBreaches.end());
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
"######],
        after: r######"    pendingForecasts.insert(previousBreaches.begin(),previousBreaches.end());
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
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
    const auto previousNeeds=defenseNeeds, previousPriorities=defensePriorities;
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = defenseDeadlines[id] = pledgedPower[id] = 0;
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    // A successful read records the key used by persistent movement decisions.
    if(!objectivesReady||country!=planningCountry||area<0||area>=static_cast<int>(objectiveValues.size()))return false;
    WatchPlanningObjective(area);value=objectiveValues[area];return true;
}

int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
    WatchPlanningThreat(area);
    std::vector<ThreatContact> result;
    const int count=static_cast<int>(areaThreatArmies.size());
    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (const auto &contact : threatContacts[horizon*count+area]) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back({g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
            std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)});
        auto &value=result.back();
        if(std::get<7>(contact)>=0)value.capturePosition=g_Scene.GetArea(std::get<7>(contact));
        value.captureMovement=std::get<8>(contact);value.captureHp=std::get<9>(contact);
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
"######],
        after: r######"    // A successful read records the key used by persistent movement decisions.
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIPlans.cpp",
        before: &[r######"    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
int EnemyPowerAfterCapture(CCountry *country, int id, int captured) {
    CArea *target = g_Scene.GetArea(captured);
    if (!target || country != planningCountry || id < 0 || id >= static_cast<int>(areaThreatArmies.size()))
        return ExpectedEnemyPower(country, id);
    int possible = 0, strongest = 0;
    for (CArmy *army : areaThreatArmies[id]) {
        bool removed = false;
        for (int i = 0; i < target->armyCount; ++i) removed |= target->GetArmy(i) == army;
        if (removed) continue;
        const int power = ArmyPower(army);
        possible = AddPower(possible, power); strongest = std::max(strongest, power);
    }
    const int concentration = g_Scene.GetArea(id)->country != country ? 33 :
        objectiveValues[id] >= 2000 ? 100 : objectiveValues[id] >= 500 ? 70 : 35;
    return strongest + (possible - strongest) * concentration / 100;
}
int CapturedThreatRelief(CCountry *country, int captured) {
    if (country != planningCountry) return 0;
    const auto cached = captureRelief.find(captured);
    if (cached != captureRelief.end()) return cached->second;
    CArea *target = g_Scene.GetArea(captured);
    if (!target) return 0;
    std::set<int> relieved;
    for (int i = 0; i < target->armyCount; ++i) {
        const auto reach = enemyReach.find(target->GetArmy(i));
        if (reach != enemyReach.end()) relieved.insert(reach->second.begin(), reach->second.end());
    }
    int strongest = 0; long long combined = 0;
    for (int id : relieved) {
        CArea *area = g_Scene.GetArea(id);
        if (area->country != country || !threats[id].capture) continue;
        const int before = ExpectedEnemyPower(country, id), after = EnemyPowerAfterCapture(country, id, captured);
        const int saved = static_cast<int>((120 + objectiveValues[id] * 2LL) * std::max(0, before - after) / std::max(1, before));
        strongest = std::max(strongest, saved); combined += saved;
    }
    return captureRelief[captured] = static_cast<int>(std::min(12000LL, strongest + (combined - strongest) / 4));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    // Equal power arguments have the same value within one synchronous evaluation.
    if (country != planningCountry || !area || area->country != country) return 0;
    WatchPlanningDefense(area->id); WatchPlanningObjective(area->id);
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = PlanningArea(g_Scene.GetAdjacentAreaID(area->id, i));
"######],
        after: r######"    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
int EnemyPowerAfterCapture(CCountry *country, int id, int captured) {
    CArea *target = PlanningArea(captured);
    if (!target || country != planningCountry || id < 0 || id >= static_cast<int>(areaThreatArmies.size()))
        return ExpectedEnemyPower(country, id);
    WatchPlanningThreat(id);WatchPlanningProjection(id);WatchPlanningObjective(id);
    int possible = 0, strongest = 0;
    for (CArmy *army : areaThreatArmies[id]) {
        bool removed = false;
        for (int i = 0; i < target->armyCount; ++i) removed |= target->GetArmy(i) == army;
        if (removed) continue;
        const int power = ArmyPower(army);
        possible = AddPower(possible, power); strongest = std::max(strongest, power);
    }
    const int concentration = g_Scene.GetArea(id)->country != country ? 33 :
        objectiveValues[id] >= 2000 ? 100 : objectiveValues[id] >= 500 ? 70 : 35;
    return strongest + (possible - strongest) * concentration / 100;
}
int CapturedThreatRelief(CCountry *country, int captured) {
    if (country != planningCountry) return 0;
    auto &cached=captureRelief[captured];
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningRules();
    CArea *target = PlanningArea(captured);
    if (!target) return 0;
    std::set<int> relieved;
    for (int i = 0; i < target->armyCount; ++i) {
        CArmy *army=target->GetArmy(i);
        const auto reach = enemyReach.find(army);
        // Observe the published footprint: switching between ordinary and
        // breakthrough routes can change it without mutating the source stack.
        const auto published=appliedForecasts.find(army);
        if(published==appliedForecasts.end()||!published->second.footprint.Valid())cached.dependency.Clear();
        if (reach != enemyReach.end()) relieved.insert(reach->second.begin(), reach->second.end());
    }
    int strongest = 0; long long combined = 0;
    for (int id : relieved) {
        CArea *area = PlanningArea(id);WatchPlanningThreat(id);
        if (area->country != country || !threats[id].capture) continue;
        const int before = ExpectedEnemyPower(country, id), after = EnemyPowerAfterCapture(country, id, captured);
        const int saved = static_cast<int>((120 + objectiveValues[id] * 2LL) * std::max(0, before - after) / std::max(1, before));
        strongest = std::max(strongest, saved); combined += saved;
    }
    return cached.value=static_cast<int>(std::min(12000LL, strongest + (combined - strongest) / 4));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    // Equal power arguments have the same value within one synchronous evaluation.
    if (country != planningCountry || !area || area->country != country) return 0;
    WatchPlanningDefense(area->id); WatchPlanningObjective(area->id);
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = PlanningArea(g_Scene.GetAdjacentAreaID(area->id, i));
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"#include "AIStrategy.h"
#include "AIPlans.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include "../ArmyTraits.h"
#include <algorithm>
#include <queue>

namespace AIStrategy {
void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
    const bool retain=reuse&&visibility.empty()&&reusePlanning&&country==owner&&damageEpoch==PlanningEpoch();
    reusePlanning = reuse && visibility.empty();
    country = owner; visible = visibility; built = false;
    contacts.clear(); vacatedContacts.clear();
    if(!retain)damageCache.clear();
    damageEpoch=PlanningEpoch();
    ++snapshot;
    if(reusePlanning){positions.clear();return;}
    std::vector<std::pair<CArmy *,CArea *>> current;
    if (country) for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area && area->country == country) for (int i = 0; i < area->armyCount; ++i)
            current.emplace_back(area->GetArmy(i),area);
    }
    const std::less<CArmy *> less;
"######],
        after: r######"#include "AIStrategy.h"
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
    newestDamage=&entry;
}

void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility, bool reuse) {
    const bool retain=reuse&&visibility.empty()&&reusePlanning&&country==owner&&damageEpoch==PlanningEpoch();
    reusePlanning = reuse && visibility.empty();
    country = owner; visible = visibility; built = false;
    contacts.clear();
    // Reset only between decisions, when no caller is borrowing a contact row.
    // Oversized MOD rosters still compute completely and release on the next reset.
    if(!retain||vacatedContacts.size()>256||vacatedCells>65536) {
        vacatedContacts.clear();vacatedCells=0;
    }
    if(!retain||orderedContacts.size()>4096||orderedCells>65536) {
        orderedContacts.clear();orderedCells=0;
    }
    if(!retain){oldestDamage=newestDamage=nullptr;damageCache.clear();screens.clear();}
    damageEpoch=PlanningEpoch();
    ++snapshot;
    if(reusePlanning){positions.clear();return;}
    std::vector<std::pair<CArmy *,CArea *>> current;
    if (country) for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area && area->country == country) for (int i = 0; i < area->armyCount; ++i)
            current.emplace_back(area->GetArmy(i),area);
    }
    const std::less<CArmy *> less;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"        while(previous!=positions.end()&&less(previous->first,entry.first))previous=positions.erase(previous);
        if(previous!=positions.end()&&previous->first==entry.first) {
            previous->second=entry.second;++previous;
        } else positions.emplace_hint(previous,entry.first,entry.second);
    }
    positions.erase(previous,positions.end());
}

void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
    if (!country) return;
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
    for (int id : sources) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) continue;
            if (vacated) {
                const auto affected = contacts.find(vacated->id);
                const bool movementThreat=std::any_of(vacatedThreats.begin(),vacatedThreats.end(),
                    [&](const ThreatContact &entry){return entry.army==army;});
                if (!movementThreat&&(affected == contacts.end() || std::none_of(affected->second.begin(), affected->second.end(),
                    [&](const Contact &entry) { return entry.army == army; }))) continue;
"######],
        after: r######"        while(previous!=positions.end()&&less(previous->first,entry.first))previous=positions.erase(previous);
        if(previous!=positions.end()&&previous->first==entry.first) {
            previous->second=entry.second;++previous;
        } else positions.emplace_hint(previous,entry.first,entry.second);
    }
    positions.erase(previous,positions.end());
}

void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
    if (!country) return;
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
    for (int id : sources) {
        CArea *source = PlanningArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) continue;
            if (vacated) {
                const auto affected = contacts.find(vacated->id);
                const bool movementThreat=std::any_of(vacatedThreats.begin(),vacatedThreats.end(),
                    [&](const ThreatContact &entry){return entry.army==army;});
                if (!movementThreat&&(affected == contacts.end() || std::none_of(affected->second.begin(), affected->second.end(),
                    [&](const Contact &entry) { return entry.army == army; }))) continue;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"            if (budget <= 0) continue;
            if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
            visited[id] = generation; remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            PlanningMoveContext movement(id,index,true);
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                const bool transitOnly=current!=id&&position!=vacated&&
                    movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
                for (int next : transitOnly?std::vector<int>{}:PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
                    if (entry == best.end() || entry->second.movement < left ||
                        (entry->second.movement == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(entry->second.position)))
                        best[next] = {source, position, army, left};
                }
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = movement.CanMoveTo(current,next,true);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyArea(owner, target, IsDiplomacyAiControlled(owner)) &&
                            (target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() || army->HasCard(CARRIER) : !army->IsNavy());
                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated || movement.CanTransitThrough(next);
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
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
}

CArea *RangedSafety::SourceOf(CArmy *army) {
    if(!army)return nullptr;
    if(reusePlanning)return PlanningArea(PlanningArmyArea(army));
    const auto found=positions.find(army);
    return found==positions.end()?nullptr:found->second;
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        if (!contacts.count(area)) for (const auto &entry : EnemyContacts(area))
            if(!entry.moveOnly)contacts[area].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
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
            projected = vacatedContacts.emplace(vacated->id, decltype(contacts){}).first;
            Build(vacated, projected->second);
        }
        if (projected->second.find(area) != projected->second.end()) snapshot = &projected->second;
    }
    static const std::vector<Contact> empty;
    const auto found = snapshot->find(area);
    return found == snapshot->end() ? empty : found->second;
}

int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    return ForecastDamage(position,remote,front,departing,eliminated,arriving,
                          remote?remote->hp:0,nullptr,-1);
}

int RangedSafety::ForecastDamage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing,
                                CArmy *eliminated, CArmy *arriving, int health, CArmy *weakened, int enemyHealth) {
    if (!position || !remote || !remote->basicAbilities || remote->hp <= 0) return 0;
    if (health <= 0) return 0;
    const auto key = std::make_tuple(position, remote, front, departing, eliminated, arriving, health, weakened, enemyHealth);
    auto cached = damageCache.find(key);
    if (cached != damageCache.end() && (cached->second.snapshot==snapshot||cached->second.reusable) &&
        cached->second.dependency.Valid()) return cached->second.value;
    if(cached==damageCache.end()) {
        if(damageCache.size()>=8192)damageCache.erase(damageCache.begin());
        cached=damageCache.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    PlanningDependency transient;
    PlanningReadScope read(cached==damageCache.end()?transient:cached->second.dependency);
    PlanningArea(position->id);WatchPlanningRules();WatchPlanningThreat(position->id);
    if(reusePlanning) {
        PlanningArea(PlanningArmyArea(remote));
        if(departing)PlanningArea(PlanningArmyArea(departing));
        if(arriving)PlanningArea(PlanningArmyArea(arriving));
    }
    std::vector<CArmy *> stack;
    if (front && front != departing) stack.push_back(front);
    if(arriving&&arriving!=front&&arriving!=departing&&position->GetArmyIdx(arriving)<0)stack.push_back(arriving);
    // A moved unit arrives at the front; merely joining a friendly stack is not protection.
    if (position->GetArmyIdx(remote) < 0 && remote != front && remote != arriving) stack.push_back(remote);
    for (int i = 0; i < position->armyCount; ++i) {
        CArmy *unit = position->GetArmy(i);
        if (unit && unit->country == remote->country && unit->hp > 0 && unit != front && unit != departing) stack.push_back(unit);
        if (unit == remote) break;
    }
    auto victim = std::find(stack.begin(), stack.end(), remote);
    if (victim == stack.end()) return 0;
    stack.erase(victim + 1, stack.end());
    std::vector<int> hp;
    for (auto unit : stack) hp.push_back(unit==remote?health:unit->hp);
    CArmy *moving = arriving&&position->GetArmyIdx(arriving)<0 ? arriving : position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    CArea *origin=SourceOf(moving?moving:departing);
    const bool opensRoute=origin&&origin!=position&&origin->armyCount==1;
    auto threats = Contacts(position->id, moving ? moving : departing);
    std::map<CArmy *, int> damageOrder;
    for (const auto &enemy : threats) damageOrder[enemy.army] =
        ForecastCombat(enemy.source, enemy.position, enemy.army, position, remote, enemy.hp<0?enemy.army->hp:enemy.hp, remote->hp).damage;
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return damageOrder[a.army] > damageOrder[b.army];
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
        if (enemy.army == eliminated) continue;
        int enemyHp = enemy.hp<0?enemy.army->hp:enemy.hp, movement = enemy.movement;
        if (enemy.army == weakened) enemyHp = std::min(enemyHp,enemyHealth);
        while (movement > 0 && enemyHp > 0 && hp.back() > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = ForecastCombat(enemy.source, enemy.position, enemy.army, position,
                                                stack[first], enemyHp, hp[first]);
"######],
        after: r######"            if (budget <= 0) continue;
            if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
            visited[id] = generation; remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            PlanningMoveContext movement(id,index,true);
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);WatchPlanningProjection(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                const bool transitOnly=current!=id&&position!=vacated&&
                    movement.CanTransitThrough(current)&&!movement.CanStopAt(current);
                for (int next : transitOnly?std::vector<int>{}:PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
                    if (entry == best.end() || entry->second.movement < left ||
                        (entry->second.movement == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(entry->second.position)))
                        best[next] = {source, position, army, left};
                }
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    WatchPlanningTransit(next,country);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = movement.CanMoveTo(current,next,true);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyArea(owner, target, IsDiplomacyAiControlled(owner)) &&
                            (target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() || army->HasCard(CARRIER) : !army->IsNavy());
                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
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
}

CArea *RangedSafety::SourceOf(CArmy *army) {
    if(!army)return nullptr;
    if(reusePlanning) {
        CArea *source=PlanningArmySource(army);
        if(source)PlanningCombatStack(source->id);
        return source;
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
            for(const auto &row:cached.contacts)cached.cells+=std::max<size_t>(1,row.second.size());
            vacatedCells+=cached.cells;
        }
        if(cached.contacts.find(area)!=cached.contacts.end())snapshot=&cached.contacts;
    }
    static const std::vector<Contact> empty;
    const auto found = snapshot->find(area);
    return found == snapshot->end() ? empty : found->second;
}

void RangedSafety::SortContacts(CArea *position,CArmy *remote,CArmy *departing,std::vector<Contact> &result) {
    result=Contacts(position->id,departing);
    std::vector<std::pair<CArmy *,int>> damageOrder;
    damageOrder.reserve(result.size());
    auto orderEntry=[&](CArmy *army) {
        return std::lower_bound(damageOrder.begin(),damageOrder.end(),army,
            [](const std::pair<CArmy *,int> &entry,CArmy *unit){return std::less<CArmy *>{}(entry.first,unit);});
    };
    for(const auto &enemy:result) {
        const int damage=ForecastCombat(enemy.source,enemy.position,enemy.army,position,remote,
            enemy.hp<0?enemy.army->hp:enemy.hp,remote->hp).damage;
        auto found=orderEntry(enemy.army);
        if(found==damageOrder.end()||found->first!=enemy.army)damageOrder.insert(found,{enemy.army,damage});
        else found->second=damage;
    }
    std::stable_sort(result.begin(),result.end(),[&](const Contact &a,const Contact &b) {
        return orderEntry(a.army)->second>orderEntry(b.army)->second;
    });
}

const std::vector<RangedSafety::Contact> &RangedSafety::OrderedContacts(
    CArea *position,CArmy *remote,CArmy *departing,std::vector<Contact> &temporary) {
    if(!reusePlanning||PlanningArmyArea(remote)<0||(departing&&PlanningArmyArea(departing)<0)) {
        SortContacts(position,remote,departing,temporary);return temporary;
    }
    const auto key=std::make_tuple(position,remote,departing);
    auto found=orderedContacts.find(key);
    if(found==orderedContacts.end())
        found=orderedContacts.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    auto &entry=found->second;
    if(entry.dependency.Valid())return entry.contacts;
    PlanningReadScope read(entry.dependency);
    WatchPlanningRules();WatchPlanningCombatArea(position->id);
    PlanningArmySource(remote);WatchPlanningCombatArmy(remote);
    orderedCells-=entry.contacts.size();
    SortContacts(position,remote,departing,entry.contacts);
    orderedCells+=entry.contacts.size();
    return entry.contacts;
}

int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    return ForecastDamage(position,remote,front,departing,eliminated,arriving,
                          remote?remote->hp:0,nullptr,-1);
}

int RangedSafety::ForecastDamage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing,
                                CArmy *eliminated, CArmy *arriving, int health, CArmy *weakened, int enemyHealth) {
    if (!position || !remote || !remote->basicAbilities || remote->hp <= 0) return 0;
    if (health <= 0) return 0;
    const auto key = std::make_tuple(position, remote, front, departing, eliminated, arriving, health, weakened, enemyHealth);
    auto cached = damageCache.find(key);
    if(cached!=damageCache.end())TouchDamage(cached->second);
    if (cached != damageCache.end() && (cached->second.snapshot==snapshot||cached->second.reusable) &&
        cached->second.dependency.Valid()) return cached->second.value;
    if(cached==damageCache.end()) {
        if(damageCache.size()>=8192) {
            auto expired=oldestDamage;oldestDamage=expired->newer;oldestDamage->older=nullptr;
            damageCache.erase(*expired->key);
        }
        cached=damageCache.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
        cached->second.key=&cached->first;TouchDamage(cached->second);
    }
    PlanningReadScope read(cached->second.dependency);
    PlanningCombatStack(position->id);WatchPlanningRules();WatchPlanningThreat(position->id);
    if(reusePlanning) {
        PlanningArmySource(remote);WatchPlanningCombatArmy(remote);
        if(front){PlanningArmySource(front);WatchPlanningCombatArmy(front);}
        if(departing){PlanningArmySource(departing);WatchPlanningCombatArmy(departing);}
        if(arriving){PlanningArmySource(arriving);WatchPlanningCombatArmy(arriving);}
    }
    struct Scratch {
        bool active=false;
        std::vector<CArmy *> stack;
        std::vector<int> hp;
        std::vector<Contact> threats;
    };
    static thread_local Scratch shared;
    Scratch nested;
    auto &scratch=shared.active?nested:shared;scratch.active=true;
    struct Release {
        Scratch &s;
        ~Release() {
            s.active=false;
            if(s.stack.capacity()>4096)std::vector<CArmy *>().swap(s.stack);
            if(s.hp.capacity()>4096)std::vector<int>().swap(s.hp);
            if(s.threats.capacity()>4096)std::vector<Contact>().swap(s.threats);
        }
    } release{scratch};
    auto &stack=scratch.stack;stack.clear();
    if (front && front != departing) stack.push_back(front);
    if(arriving&&arriving!=front&&arriving!=departing&&position->GetArmyIdx(arriving)<0)stack.push_back(arriving);
    // A moved unit arrives at the front; merely joining a friendly stack is not protection.
    if (position->GetArmyIdx(remote) < 0 && remote != front && remote != arriving) stack.push_back(remote);
    for (int i = 0; i < position->armyCount; ++i) {
        CArmy *unit = position->GetArmy(i);
        if (unit && unit->country == remote->country && unit->hp > 0 && unit != front && unit != departing) stack.push_back(unit);
        if (unit == remote) break;
    }
    auto victim = std::find(stack.begin(), stack.end(), remote);
    if (victim == stack.end()) { cached->second.dependency.Clear();return 0; }
    stack.erase(victim + 1, stack.end());
    auto &hp=scratch.hp;hp.clear();hp.reserve(stack.size());
    for (auto unit : stack) hp.push_back(unit==remote?health:unit->hp);
    CArmy *moving = arriving&&position->GetArmyIdx(arriving)<0 ? arriving : position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    const auto &threats=OrderedContacts(position,remote,moving?moving:departing,scratch.threats);
    size_t first = 0;
    for (const auto &enemy : threats) {
        if (enemy.army == eliminated) continue;
        int enemyHp = enemy.hp<0?enemy.army->hp:enemy.hp, movement = enemy.movement;
        if (enemy.army == weakened) enemyHp = std::min(enemyHp,enemyHealth);
        while (movement > 0 && enemyHp > 0 && hp.back() > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = ForecastCombat(enemy.source, enemy.position, enemy.army, position,
                                                stack[first], enemyHp, hp[first]);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if(position->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)movement=0;
            else if (!freeKill) movement -= std::max(1, ability->attackCost);
            if(forecast.counter>0&&CanArmyRetreatFrom(enemy.position,enemy.army))break;
        }
        if (hp.back() <= 0) break;
    }
    const int damage = std::min(health, std::max(0, health - hp.back()));
    if (cached != damageCache.end()) {
        cached->second.value=damage;cached->second.snapshot=snapshot;
        // Vacating a sole blocker opens hypothetical routes which are rebuilt
        // per decision; ordinary contacts have versioned dependency tracking.
        cached->second.reusable=reusePlanning&&!opensRoute;
    }
    return damage;
}

int RangedSafety::AttackDamage(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit,bool coordinatedBreach) {
    const int health=std::max(0,army->hp-hit.counter);
    if(health==0)return army->hp;
    CArmy *defender=target->GetArmy(0);
    const bool removed=coordinatedBreach||CanGuaranteeKill(army,source,defender,target);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
"######],
        after: r######"                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if(position->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)movement=0;
            else if (!freeKill) movement -= std::max(1, ability->attackCost);
            if(forecast.counter>0&&CanArmyRetreatFrom(enemy.position,enemy.army))break;
        }
        if (hp.back() <= 0) break;
    }
    const int damage = std::min(health, std::max(0, health - hp.back()));
    if (cached != damageCache.end()) {
        cached->second.value=damage;cached->second.snapshot=snapshot;
        // Hypothetical vacated routes now publish their complete dependencies too.
        cached->second.reusable=reusePlanning;
    }
    return damage;
}

int RangedSafety::AttackDamage(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit,bool coordinatedBreach) {
    const int health=std::max(0,army->hp-hit.counter);
    if(health==0)return army->hp;
    CArmy *defender=target->GetArmy(0);
    const bool removed=coordinatedBreach||CanGuaranteeKill(army,source,defender,target);
    const int enemyHealth=removed?0:std::min(defender->GetMaxStrength(),
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[r######"    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}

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

CArmy *RangedSafety::FormationScreen(CArea *position, CArmy *incoming) {
    if(!position||position->country!=country)return nullptr;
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
"######],
        after: r######"    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}

CArmy *RangedSafety::BestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
    if(!position||!reusePlanning||PlanningArmyArea(remote)<0)
        return ComputeBestScreen(position,remote,eliminated);
    const ScreenKey key{position,remote,eliminated,false};
    auto found=screens.find(key);
    if(found==screens.end()) {
        if(screens.size()>=4096)screens.erase(screens.begin());
        found=screens.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningRules();
    PlanningCombatStack(position->id);PlanningArmySource(remote);WatchPlanningCombatArmy(remote);
    cached.value=ComputeBestScreen(position,remote,eliminated);return cached.value;
}

CArmy *RangedSafety::ComputeBestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
    if(!position||position->country!=remote->country)return nullptr;
    if(Contacts(position->id,remote).empty())return nullptr;
    CArmy *best=nullptr;int damage=Damage(position,remote,remote,nullptr,eliminated);
    for(int i=0;i<position->armyCount;++i){auto guard=position->GetArmy(i);
        if(!guard||guard==remote||guard->hp<=0||guard->country!=remote->country||IsRemote(guard)||guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        int protectedDamage=Damage(position,remote,guard,nullptr,eliminated);
        if(protectedDamage<damage){damage=protectedDamage;best=guard;}
    }
    return best;
}

CArmy *RangedSafety::FormationScreen(CArea *position, CArmy *incoming) {
    if(!position||!reusePlanning||(incoming&&PlanningArmyArea(incoming)<0))
        return ComputeFormationScreen(position,incoming);
    const ScreenKey key{position,incoming,nullptr,true};
    auto found=screens.find(key);
    if(found==screens.end()) {
        if(screens.size()>=4096)screens.erase(screens.begin());
        found=screens.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
    auto &cached=found->second;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.h",
        before: &[r######"#pragma once

#include <map>
#include <tuple>
#include <vector>
#include "AIPlanningCache.h"

struct CArea;
struct CArmy;
struct CCountry;

namespace AIStrategy {
struct CombatForecast;
// A read-only, one-decision snapshot. It never creates orders or campaign plans.
class RangedSafety {
"######],
        after: r######"#pragma once

#include <map>
#include <tuple>
#include <vector>
#include <unordered_map>
#include "AIPlanningCache.h"

struct CArea;
struct CArmy;
struct CCountry;

namespace AIStrategy {
struct CombatForecast;
// A read-only, one-decision snapshot. It never creates orders or campaign plans.
class RangedSafety {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.h",
        before: &[r######"    int Risk(CArea *position, CArmy *remote, CArmy *front = nullptr,
              CArmy *departing = nullptr, CArmy *eliminated = nullptr, CArmy *arriving = nullptr);
    int MoveValue(CArea *source, CArea *target, CArmy *army);
    int DepartureValue(CArea *source, CArmy *army);
    CArmy *BestScreen(CArea *position, CArmy *remote, CArmy *eliminated = nullptr);
    CArmy *FormationScreen(CArea *position, CArmy *incoming = nullptr);
    int ArrivalDamage(CArea *position, CArmy *incoming);
    int AttackDamage(CArea *source, CArmy *army, CArea *target, const CombatForecast &hit, bool coordinatedBreach = false);
private:
    CArea *SourceOf(CArmy *army);
    int ForecastDamage(CArea *position, CArmy *army, CArmy *front, CArmy *departing,
                       CArmy *eliminated, CArmy *arriving, int health, CArmy *weakened, int enemyHealth);
    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
    CCountry *country = nullptr;
    bool built = false;
    bool reusePlanning = false;
    std::uint64_t damageEpoch = 0;
    std::uint64_t snapshot = 0;
    std::vector<unsigned char> visible;
    std::map<int, std::vector<Contact>> contacts;
    std::map<CArmy *, CArea *> positions;
    std::map<int, std::map<int, std::vector<Contact>>> vacatedContacts;
    struct DamageSnapshot { PlanningDependency dependency; int value=0; std::uint64_t snapshot=0; bool reusable=false; };
    std::map<std::tuple<CArea *, CArmy *, CArmy *, CArmy *, CArmy *, CArmy *, int, CArmy *, int>, DamageSnapshot> damageCache;
};
}
"######],
        after: r######"    int Risk(CArea *position, CArmy *remote, CArmy *front = nullptr,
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
    struct ScreenSnapshot { PlanningDependency dependency;CArmy *value=nullptr; };
    std::map<ScreenKey,ScreenSnapshot> screens;
    CCountry *country = nullptr;
    bool built = false;
    bool reusePlanning = false;
    std::uint64_t damageEpoch = 0;
    std::uint64_t snapshot = 0;
    std::vector<unsigned char> visible;
    std::map<int, std::vector<Contact>> contacts;
    std::map<CArmy *, CArea *> positions;
    struct VacatedSnapshot {
        PlanningDependency dependency;
        std::map<int,std::vector<Contact>> contacts;
        size_t cells=0;
    };
    std::map<int,VacatedSnapshot> vacatedContacts;
    size_t vacatedCells=0;
    struct OrderedSnapshot { PlanningDependency dependency;std::vector<Contact> contacts; };
    std::map<std::tuple<CArea *,CArmy *,CArmy *>,OrderedSnapshot> orderedContacts;
    size_t orderedCells=0;
    using DamageKey=std::tuple<CArea *, CArmy *, CArmy *, CArmy *, CArmy *, CArmy *, int, CArmy *, int>;
    struct DamageKeyHash {
        template<typename T> static void Add(size_t &value,const T &part) {
            value^=std::hash<T>{}(part)+size_t(0x9e3779b9)+(value<<6)+(value>>2);
        }
        size_t operator()(const DamageKey &key) const {
            size_t value=0;
            Add(value,std::get<0>(key));Add(value,std::get<1>(key));Add(value,std::get<2>(key));
            Add(value,std::get<3>(key));Add(value,std::get<4>(key));Add(value,std::get<5>(key));
            Add(value,std::get<6>(key));Add(value,std::get<7>(key));Add(value,std::get<8>(key));
            value^=value>>16;value*=size_t(0x7feb352d);
            value^=value>>15;value*=size_t(0x846ca68b);return value^(value>>16);
        }
    };
    struct DamageSnapshot {
        PlanningDependency dependency; int value=0; std::uint64_t snapshot=0; bool reusable=false;
        const DamageKey *key=nullptr;
        DamageSnapshot *older=nullptr,*newer=nullptr;
    };
    std::unordered_map<DamageKey,DamageSnapshot,DamageKeyHash> damageCache;
    DamageSnapshot *oldestDamage=nullptr,*newestDamage=nullptr;
    void TouchDamage(DamageSnapshot &entry);
};
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"#include <algorithm>
#include <cctype>
#include <climits>
#include <queue>
#include <map>
#include <set>
#include <string>
#include <tuple>
#include <vector>
#include <unordered_map>

namespace {

using AttackCandidateKey = std::tuple<int, int, int>;
std::set<AttackCandidateKey> g_attackCandidateMarks;
int g_planningDepth = 0;
std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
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
    bool attackable = false;
};
std::map<CCountry *, PlanningTargets> g_planningTargets;

PlanningTargets GetPlanningTargets(CCountry *country) {
"######],
        after: r######"#include <algorithm>
#include <cctype>
#include <climits>
#include <queue>
#include <map>
#include <set>
#include <string>
#include <tuple>
#include <vector>
#include <unordered_map>
#include <array>
#include <memory>

namespace {

using AttackCandidateKey = std::tuple<int, int, int>;
std::set<AttackCandidateKey> g_attackCandidateMarks;
int g_planningDepth = 0;
std::map<std::pair<CCountry *, bool>, int> g_planningMaintenance;
std::map<std::pair<CCountry *, bool>, int> g_planningIncome;
std::map<CCountry *, bool> g_planningHoard;
struct CachedArmyValue { AIStrategy::PlanningDependency dependency{true}; int value=0; };
struct ArmyValueCache {
    std::unordered_map<const CArmy *,CachedArmyValue> values;
    std::array<std::pair<const CArmy *,CachedArmyValue *>,1024> recent{};
    static size_t Slot(const CArmy *army) {
        const auto address=reinterpret_cast<uintptr_t>(army);
        return ((address>>4)^(address>>14))&1023;
    }
    void ClearArmyValues() { recent.fill({nullptr,nullptr});values.clear(); }
    CachedArmyValue &FindArmyValue(const CArmy *army) {
        auto &slot=recent[Slot(army)];
        if(slot.first==army&&slot.second)return *slot.second;
        auto found=values.find(army);
        if(found==values.end()) {
            if(values.size()>=8192) {
                const auto oldest=values.begin();auto &prior=recent[Slot(oldest->first)];
                if(prior.first==oldest->first)prior={nullptr,nullptr};
                values.erase(oldest);
            }
            found=values.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
        }
        slot={army,&found->second};return found->second;
    }
};
ArmyValueCache g_planningArmyPower,g_planningUnitValue;
std::uint64_t g_armyValueEpoch=0;
std::map<std::tuple<CCountry *, CArea *, unsigned int>, int> g_planningAreaValue;

int ReadArmyValue(ArmyValueCache &values,const CArmy *army,
                  int (*calculate)(const CArmy *)) {
    // Movement and changes to another stack member do not alter this unit's value.
    if(g_planningDepth<=0)return calculate(army);
    if(g_armyValueEpoch!=AIStrategy::PlanningWorldEpoch()) {
        g_planningArmyPower.ClearArmyValues();g_planningUnitValue.ClearArmyValues();g_armyValueEpoch=AIStrategy::PlanningWorldEpoch();
    }
    auto &cached=values.FindArmyValue(army);
    if(cached.dependency.Valid())return cached.value;
    const int source=AIStrategy::PlanningArmyArea(const_cast<CArmy *>(army));
    if(source<0)return calculate(army);
    AIStrategy::PlanningReadScope read(cached.dependency);
    if(!AIStrategy::WatchPlanningCombatArmy(const_cast<CArmy *>(army)))AIStrategy::PlanningArea(source);
    AIStrategy::WatchPlanningRules();
    cached.value=calculate(army);return cached.value;
}

struct PlanningTargets {
    bool strategic = false;
    bool attackable = false;
};
std::map<CCountry *, PlanningTargets> g_planningTargets;

PlanningTargets GetPlanningTargets(CCountry *country) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    if (first == second) return true;
    if (IsDiplomacyEnabled()) return AreDiplomaticAllies(first, second);
    return first->alliance == second->alliance &&
           first->alliance != NEUTRAL && first->alliance != NO_BELONGING;
}

bool IsValidAreaId(int areaId) {
    return areaId >= 0 && areaId < g_Scene.GetNumAreas();
}

std::string LowerTypeName(const CArmy *army) {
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
"######],
        after: r######"    if (first == second) return true;
    if (IsDiplomacyEnabled()) return AreDiplomaticAllies(first, second);
    return first->alliance == second->alliance &&
           first->alliance != NEUTRAL && first->alliance != NO_BELONGING;
}

bool IsValidAreaId(int areaId) {
    return areaId >= 0 && areaId < g_Scene.GetNumAreas();
}

std::string LowerDefinitionTypeName(const ArmyDef *definition) {
    if(!definition)return {};
    const char *name=GetArmyDefTypeName(const_cast<ArmyDef *>(definition));
    if (name == nullptr) return std::string();
    struct Name { const ArmyDef *definition=nullptr;std::string original,lower; };
    static thread_local std::array<Name,128> names;
    const auto address=reinterpret_cast<uintptr_t>(definition);
    auto &cached=names[((address>>4)^(address>>12))&127];
    if(cached.definition==definition&&cached.original==name)return cached.lower;
    std::string result(name);
    for (char &value: result) {
        value = static_cast<char>(std::tolower(static_cast<unsigned char>(value)));
    }
    if(result.size()<=1024) {
        cached.definition=definition;cached.original=name;cached.lower=result;
    }
    return result;
}

std::string LowerTypeName(const CArmy *army) {
    return army?LowerDefinitionTypeName(army->basicAbilities):std::string{};
}

int AreaArmyHp(const CArea *area) {
    return area == nullptr ? 0 : std::max(0, const_cast<CArea *>(area)->calcAreaArmyHp(false));
}

int AreaLandArmyHp(const CArea *area) {
    if (area == nullptr) return 0;
    CArea *mutableArea = const_cast<CArea *>(area);
    int result = 0;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    return name.find("submarine") != std::string::npos || name == "sub" ||
           name.find("潜艇") != std::string::npos;
}

bool IsMachineGun(const CArmy *army) {
    return army != nullptr && IsMachineGun(army->basicAbilities);
}

bool IsMachineGun(const ArmyDef *armyDef) {
    if (armyDef == nullptr) return false;
    const char *typeName = GetArmyDefTypeName(const_cast<ArmyDef *>(armyDef));
    std::string name = typeName != nullptr ? typeName : "";
    for (char &value: name) {
        value = static_cast<char>(std::tolower(static_cast<unsigned char>(value)));
    }
    return name.find("machinegun") != std::string::npos ||
           name.find("machine gun") != std::string::npos ||
           name.find("machine-gun") != std::string::npos ||
           name.find("machine_gun") != std::string::npos ||
           name.find("机枪") != std::string::npos ||
           name == "mg";
}

bool IsInfantry(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
"######],
        after: r######"    return name.find("submarine") != std::string::npos || name == "sub" ||
           name.find("潜艇") != std::string::npos;
}

bool IsMachineGun(const CArmy *army) {
    return army != nullptr && IsMachineGun(army->basicAbilities);
}

bool IsMachineGun(const ArmyDef *armyDef) {
    if (armyDef == nullptr) return false;
    const std::string name=LowerDefinitionTypeName(armyDef);
    return name.find("machinegun") != std::string::npos ||
           name.find("machine gun") != std::string::npos ||
           name.find("machine-gun") != std::string::npos ||
           name.find("machine_gun") != std::string::npos ||
           name.find("机枪") != std::string::npos ||
           name == "mg";
}

bool IsInfantry(const CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) return false;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"using BattleKey = std::tuple<CArea *, CArmy *, CArea *, CArea *, CArmy *, int, int, int, int>;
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
"######],
        after: r######"using BattleKey = std::tuple<CArea *, CArmy *, CArea *, CArea *, CArmy *, int, int, int, int>;
struct BattleKeyHash {
    template<typename T> static void Add(size_t &value,const T &part) {
        value^=std::hash<T>()(part)+size_t(0x9e3779b9)+(value<<6)+(value>>2);
    }
    size_t operator()(const BattleKey &key) const {
        size_t value=0;
        Add(value,std::get<0>(key));Add(value,std::get<1>(key));Add(value,std::get<2>(key));
        Add(value,std::get<3>(key));Add(value,std::get<4>(key));Add(value,std::get<5>(key));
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
    else if(oldestBattle==&battle)oldestBattle=battle.newer;
    if(battle.newer)battle.newer->older=battle.older;
    battle.older=newestBattle;battle.newer=nullptr;
    if(newestBattle)newestBattle->newer=&battle;
    else oldestBattle=&battle;
    newestBattle=&battle;
}

void ResetBattleCache() {
    for(size_t i=0;i<battleCount;++i)battleEntries[i].dependency.Clear();
    battleIndex.fill(0);battleCount=0;oldestBattle=newestBattle=nullptr;
}

CachedBattle &ReadBattleCache(const BattleKey &key) {
    const size_t hash=BattleKeyHash{}(key),mask=BattleIndexSize-1;
    size_t position=hash&mask;
    while(battleIndex[position]) {
        auto &entry=battleEntries[battleIndex[position]-1];
        if(entry.hash==hash&&entry.key==key){TouchBattle(entry);return entry;}
        position=(position+1)&mask;
    }
    if(!battleEntries)battleEntries.reset(new CachedBattle[BattleCapacity]);
    CachedBattle *entry;
    if(battleCount<BattleCapacity)entry=&battleEntries[battleCount++];
    else {
        entry=oldestBattle;oldestBattle=entry->newer;oldestBattle->older=nullptr;
        size_t hole=entry->hash&mask;
        const auto index=static_cast<unsigned int>(entry-battleEntries.get()+1);
        while(battleIndex[hole]!=index)hole=(hole+1)&mask;
        // Close the probe cluster on removal; tombstones must not accumulate
        // as a long battle replaces entries. Entry addresses stay fixed.
        for(size_t next=(hole+1)&mask;battleIndex[next];next=(next+1)&mask) {
            const size_t home=battleEntries[battleIndex[next]-1].hash&mask;
            if(((next-home)&mask)>=((next-hole)&mask)) {
                battleIndex[hole]=battleIndex[next];hole=next;
            }
        }
        battleIndex[hole]=0;
        entry->dependency.Clear();
        position=hash&mask;
        while(battleIndex[position])position=(position+1)&mask;
    }
    entry->key=key;entry->hash=hash;entry->older=entry->newer=nullptr;
    battleIndex[position]=static_cast<unsigned int>(entry-battleEntries.get()+1);
    TouchBattle(*entry);
    return *entry;
}

std::vector<int> LegalAttackTargets(CArea *source, CArea *position, int index) {
    CArmy *army = source->GetArmy(index);
    std::vector<int> candidates;
    CCountry *attacker = army->country != nullptr ? army->country : source->country;
    if (!GetPlanningTargets(attacker).attackable) return candidates;
    const bool graphRange = !army->basicAbilities->UsesCombatRadius() &&
                           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE;
    if (army->basicAbilities->UsesCombatRadius()) {
        float radius = army->GetCombatRadius(attacker);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"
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
"######],
        after: r######"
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
        CCountry *owner = source->country;
        ArmyDef *air = CObjectDef::Instance()->GetArmyDef(AIRSTRIKE_ARMY, owner->name);
        const int bonus = GetMedalLevelRule(AIR_FORCE_MEDAL,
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
    found->second.value = result;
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"        army->GetNumDices() * std::max(0.0f, ability->attackMultiplier);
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
    const int safety=static_cast<int>(std::max(0LL,1024-hit.counterRisk*1024LL/std::max(1,army->hp)));
    const int efficiency=static_cast<int>(std::min(4095LL,hit.damage*1024LL/std::max(1,hit.counter+1)));
    return (hit.counterRisk==0?1000000:0)+safety*4096+efficiency;
}

void CoordinateAttacks(std::vector<AttackCandidate> &attacks,RangedSafety &safety) {
    MAP_TIMING_SCOPE("ai-fire-order");
    std::map<int,std::vector<size_t>> targets;
    for(size_t i=0;i<attacks.size();++i) {
        auto &attack=attacks[i];
        if(attack.value<=0||!SustainableAttack(attack.army,attack.hit,attack.army->hp)) {attack.value=0;continue;}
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
        after: r######"        army->GetNumDices() * std::max(0.0f, ability->attackMultiplier);
    const double endurance = (army->hp + std::max(0, defenseBonus) * army->GetNumDices() * 3) /
        std::max(0.1f, ability->receivedDamageMultiplier);
    const int result = static_cast<int>(std::min(1000000.0, endurance + fire *
        (ability->retainMovementOnKill ? 5 : 4)));
    return result;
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
    // against an intact strong stack into a deliberate sacrifice.
    if(!SustainableAttack(army,hit,army->hp)&&hit.killChance<0.90)return false;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,source->id)) {
        CArea *rear=PlanningArea(id);
        if(!rear||!rear->info.enable||rear->country!=army->country)continue;
        for(int i=0;i<rear->armyCount;++i) {
            CArmy *unit=rear->GetArmy(i);
            if(unit&&unit->active&&unit->movement>=GetArmyTransitionMovementCost(unit,id,source->id)&&
               IsLandCombat(unit)&&!NeedsRecovery(unit)&&!IsConquestScenarioArmyMovementBlocked(unit,id))return true;
        }
    }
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"            else damage+=attack.hit.damage;
        }
        for(const auto &guard:guardedDamage)damage+=guard.second;
        const bool breach=damage>=defender->hp;
        bool selected=false;
        for(size_t i:order) {
            auto &attack=attacks[i];
            const auto &hit=attack.hit;
            const int gain=DamageValue(defender,hit.damage),loss=DamageValue(attack.army,hit.counter);
            const bool decisive=breach||hit.killChance>=0.90;
            if(selected||(hit.counter>0&&!decisive&&gain*5LL<loss*4LL)) {attack.value=0;continue;}
            const int exposure=safety.AttackDamage(attack.source,attack.army,target,hit,false);
            const int added=std::max(0,exposure-hit.counter-safety.Damage(attack.source,attack.army));
            const int risk=DamageValue(attack.army,added);
            if(exposure>=attack.army->hp&&!decisive&&gain<=loss+risk) {
                attack.value=0;continue;
            }
            attack.value=std::max(1,attack.value-std::min(attack.value/2,risk));
            if(breach)attack.value+=240;
            selected=true;
        }
    }
}

bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target) {
"######],
        after: r######"            else damage+=attack.hit.damage;
        }
        for(const auto &guard:guardedDamage)damage+=guard.second;
        const bool breach=damage>=defender->hp;
        bool selected=false;
        for(size_t i:order) {
            auto &attack=attacks[i];
            const auto &hit=attack.hit;
            const int gain=DamageValue(defender,hit.damage),loss=DamageValue(attack.army,hit.counter);
            const bool decisive=breach||hit.killChance>=0.90;
            const bool pressure=CongestedGroundExchange(attack.source,attack.army,target,hit);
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"        return distance > 0 && distance < radius;
    }
    if (ability->targetingMode == ARMY_TARGET_RANGE) {
        const auto range = PlanningGraphRange(position->id,
                std::max(1, ability->minRange), ability->maxRange);
        return std::find(range.begin(), range.end(), target->id) != range.end();
    }
    return g_Scene.CheckAdjacent(position->id, target->id);
}

std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position) {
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
"######],
        after: r######"        return distance > 0 && distance < radius;
    }
    if (ability->targetingMode == ARMY_TARGET_RANGE) {
        const auto range = PlanningGraphRange(position->id,
                std::max(1, ability->minRange), ability->maxRange);
        return std::find(range.begin(), range.end(), target->id) != range.end();
    }
    return g_Scene.CheckAdjacent(position->id, target->id);
}

void FillPlanningAttackRange(CCountry *country, CArmy *army, CArea *position, std::vector<int> &targets) {
    targets.clear();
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
    else {
        const int count=g_Scene.GetNumAdjacentAreas(position->id);
        targets.reserve(count);
        for(int i=0;i<count;++i)targets.push_back(g_Scene.GetAdjacentAreaID(position->id,i));
    }
    targets.erase(std::remove_if(targets.begin(), targets.end(), [&](int id) {
        WatchPlanningTransit(id, country);
        CArea *target = g_Scene.GetArea(id);
        if (!target || !target->info.enable || target==position) return true;
        if (!usesRadius) return false;
        const float distance = g_Scene.GetTwoAreasDistance(position->id, id);
        return distance <= 0 || distance >= radius;
    }), targets.end());
}

std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position) {
    std::vector<int> targets;FillPlanningAttackRange(country,army,position,targets);return targets;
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
    struct CachedTargets { PlanningDependency dependency{true}; std::vector<int> ids; };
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
    if(epoch!=PlanningWorldEpoch()){lookup.clear();targets.clear();cells=0;epoch=PlanningWorldEpoch();}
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"    }
    // Price the same income horizon when taking a site as when retaining it.
    // A low ceiling here used to make an ordinary town rival a major income hub.
    const int value=IntrinsicAreaValue(area);
    int approach = 0;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
    }
    const int result = std::min(8000,value+approach);
    if (g_planningDepth > 0) g_planningAreaValue.emplace(key, result);
    return result;
}

int DepartureRisk(CArea *source, CArmy *army) {
    const int captureRisk=DefenseDamageRisk(source,army,0);
    // Screens may reinforce a necessary guard, but cannot create another
    // reservation when the remaining stack still prevents next-turn capture.
"######],
        after: r######"    }
    // Price the same income horizon when taking a site as when retaining it.
    // A low ceiling here used to make an ordinary town rival a major income hub.
    const int value=IntrinsicAreaValue(area);
    int approach = 0;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *next = g_Scene.GetAdjacentArea(area->id, i);
        if (!IsEnemy(country, next) || !next->info.enable) continue;
        approach = std::max(approach, std::min(180,
                CActionAssist::Instance()->calcAreaValue(next) / 2 + (next->armyCount > 0 ? 90 : 0)));
        if(IsEnemy(country,area)&&next->country==area->country&&
           (area->GetCityLevel()>0||area->info.areaType==CAPITAL||area->info.areaType==LARGE_CITY)) {
            PlanningCombatStack(next->id);
            for(int index=0;index<next->armyCount;++index) {
                CArmy *elite=next->GetArmy(index);
                if(NeedsRecovery(elite))approach=std::max(approach,600+std::min(1200,UnitStrategicValue(elite)/2));
            }
        }
    }
    const int result = std::min(8000,value+approach);
    if (g_planningDepth > 0) g_planningAreaValue.emplace(key, result);
    return result;
}

int DepartureRisk(CArea *source, CArmy *army) {
    const int captureRisk=DefenseDamageRisk(source,army,0);
    // Screens may reinforce a necessary guard, but cannot create another
    // reservation when the remaining stack still prevents next-turn capture.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r######"        const auto &forecast = attack.estimate;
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
        choices.push_back({attack.source,attack.target,attack.army,forecast,score});
    }
    CoordinateAttacks(choices,rangedSafety);
    for(const auto &attack:choices)g_tacticalAttacks[attack.army].emplace_back(attack.target->id,attack.value);
}

const std::vector<std::pair<int, int>> &AttackOptions(CArmy *army) {
    static const std::vector<std::pair<int, int>> empty;
    auto found = g_tacticalAttacks.find(army);
"######],
        after: r######"        const auto &forecast = attack.estimate;
        int score = AttackValue(attack.source, attack.source, attack.army, attack.target, forecast);
        if (focusedDamage[attack.target->id] >= defender->hp && forecast.damage > 1) score += 180;
        if (forecast.counter == 0 && forecast.loss == 0 && forecast.damage > 1)
            score += std::min(240, counterRisk[attack.target->id] * 2);
        else if (forecast.damage < defender->hp && safePreparation[attack.target->id] > 1)
            score -= std::min(180, forecast.loss * 2);
        score -= HoldValue(attack.source, attack.army);
        score += OperationAttackValue(attack.army, attack.target->id);
        score += CampaignTargetBonus(attack.army, attack.target->id);
        if(forecast.counterRisk==0&&forecast.loss==0&&forecast.damage>0)score=std::max(1,score);
        score = ConstrainAttackValue(attack.source, attack.army, attack.target, forecast, score);
        choices.push_back({attack.source,attack.target,attack.army,forecast,score});
    }
    CoordinateAttacks(choices,rangedSafety);
    for(const auto &attack:choices)g_tacticalAttacks[attack.army].emplace_back(attack.target->id,attack.value);
}

const std::vector<std::pair<int, int>> &AttackOptions(CArmy *army) {
    static const std::vector<std::pair<int, int>> empty;
    auto found = g_tacticalAttacks.find(army);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.h",
        before: &[r######"};
class RangedSafety;
RangedSafety &BeginSafetyPlanning(CCountry *country);
struct AttackCandidate {
    CArea *source, *target;
    CArmy *army;
    CombatForecast hit;
    int value;
};
bool SustainableAttack(CArmy *army, const CombatForecast &hit, int health);
int AttackInitiative(CArmy *army, const CombatForecast &hit);
void CoordinateAttacks(std::vector<AttackCandidate> &attacks, RangedSafety &safety);
CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp,
                              int extraAttack = 0, int extraDefense = 0);
std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position);
std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position);
bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target);
}

#endif
"######],
        after: r######"};
class RangedSafety;
RangedSafety &BeginSafetyPlanning(CCountry *country);
struct AttackCandidate {
    CArea *source, *target;
    CArmy *army;
    CombatForecast hit;
    int value;
};
bool SustainableAttack(CArmy *army, const CombatForecast &hit, int health);
bool CongestedGroundExchange(CArea *source,CArmy *army,CArea *target,const CombatForecast &hit);
int AttackInitiative(CArmy *army, const CombatForecast &hit);
void CoordinateAttacks(std::vector<AttackCandidate> &attacks, RangedSafety &safety);
CombatForecast ForecastCombat(CArea *source, CArea *position, CArmy *army, CArea *target,
                              CArmy *defender, int attackerHp, int defenderHp,
                              int extraAttack = 0, int extraDefense = 0);
std::vector<int> PlanningAttackTargets(CCountry *country, CArmy *army, CArea *position);
std::vector<int> PlanningAttackRange(CCountry *country, CArmy *army, CArea *position);
void FillPlanningAttackRange(CCountry *country, CArmy *army, CArea *position, std::vector<int> &targets);
bool PlanningAttackReach(CCountry *country, CArmy *army, CArea *position, CArea *target);
}

#endif
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"            }
            // Splash needs the full friendly-fire and stack simulation below.
            if(army->basicAbilities->adjacentSplashPercent>0||army->basicAbilities->stackSplashFalloff>0)continue;
            for(int targetId:PlanningAttackTargets(country,army,source)) {
                const auto ability=army->basicAbilities;
                const bool legal=ability->targetingMode==ARMY_TARGET_RANGE&&!ability->UsesCombatRadius()?
                    CActionAssist::Instance()->aiCheckAttackable(id,targetId,index,id):g_Scene.CheckAttackable(id,targetId,index);
                if(!legal)continue;
                CArea *target=g_Scene.GetArea(targetId);CArmy *defender=target->GetArmy(0);
                const auto hit=ForecastCombat(source,source,army,target,defender,army->hp,defender->hp);
                if(!SustainableAttack(army,hit,army->hp))continue;
                if(CombatDamageValue(defender,hit.damage)*5<CombatDamageValue(army,hit.counter)*3)continue;
                attacks.push_back({source,target,army,index,hit});
            }
        }
    }
    if(attacks.empty()&&captures.empty())return false;
    // The operation roster owns defense reservations. A second, independent
    // power quota here double-counted scarce relief and vetoed viable captures.
    int best=0;
    int capturePriority=-1;
    int captureUnitValue=INT_MAX;
"######],
        after: r######"            }
            // Splash needs the full friendly-fire and stack simulation below.
            if(army->basicAbilities->adjacentSplashPercent>0||army->basicAbilities->stackSplashFalloff>0)continue;
            for(int targetId:PlanningAttackTargets(country,army,source)) {
                const auto ability=army->basicAbilities;
                const bool legal=ability->targetingMode==ARMY_TARGET_RANGE&&!ability->UsesCombatRadius()?
                    CActionAssist::Instance()->aiCheckAttackable(id,targetId,index,id):g_Scene.CheckAttackable(id,targetId,index);
                if(!legal)continue;
                CArea *target=g_Scene.GetArea(targetId);CArmy *defender=target->GetArmy(0);
                const auto hit=ForecastCombat(source,source,army,target,defender,army->hp,defender->hp);
                const bool pressure=CongestedGroundExchange(source,army,target,hit);
                if(!SustainableAttack(army,hit,army->hp)&&!pressure)continue;
                if(!pressure&&CombatDamageValue(defender,hit.damage)*5<CombatDamageValue(army,hit.counter)*3)continue;
                attacks.push_back({source,target,army,index,hit});
            }
        }
    }
    if(attacks.empty()&&captures.empty())return false;
    // The operation roster owns defense reservations. A second, independent
    // power quota here double-counted scarce relief and vetoed viable captures.
    int best=0;
    int capturePriority=-1;
    int captureUnitValue=INT_MAX;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"        const int gain=CombatDamageValue(defender,hit.damage),loss=CombatDamageValue(army,hit.counter);
        // Necessary guards are a constraint; attack rewards cannot release them.
        const int capture=mayAdvance?static_cast<int>(objective*hit.killChance):0;
        if(risk>gain*3+capture)continue;
        long long score=180+gain*6LL-loss*3LL-risk+capture+
            objective*static_cast<long long>(std::min(hit.damage,target->calcAreaArmyHp(false)))/std::max(1,target->calcAreaArmyHp(false));
        score+=static_cast<int>((240+VictoryAttackValue(defender))*hit.killChance);
        score-=static_cast<int>((UnitStrategicValue(army)+VictoryArmyValue(army)*2LL)*hit.deathChance);
        score+=CampaignTargetBonus(army,target->id);
        if(hit.counter==0&&hit.damage>1)score+=240;
        if(leavingRisk>0&&(mayAdvance||retreats)&&(!reliable||EnemyPowerAfterCapture(country,source->id,target->id)>0))
            score-=static_cast<long long>(safety.DepartureValue(source,army)*(retreats?1.0:hit.killChance));
        const int remaining=CombatMovementAfterAttack(army,target,army->movement,false,true);
        const auto captureOpportunity=captureOpportunities.find(army);
        if(captureOpportunity!=captureOpportunities.end()&&
           (remaining<captureOpportunity->second.cost||mayAdvance||retreats)) {
            // Do not spend the only arrival movement on ordinary combat while
            // a more valuable empty site is executable by this same unit.
            if(captureOpportunity->second.priority>0&&
               !(guaranteed&&mayAdvance&&StrategicSiteValue(target)>=captureOpportunity->second.priority)&&
"######],
        after: r######"        const int gain=CombatDamageValue(defender,hit.damage),loss=CombatDamageValue(army,hit.counter);
        // Necessary guards are a constraint; attack rewards cannot release them.
        const int capture=mayAdvance?static_cast<int>(objective*hit.killChance):0;
        if(risk>gain*3+capture)continue;
        long long score=180+gain*6LL-loss*3LL-risk+capture+
            objective*static_cast<long long>(std::min(hit.damage,target->calcAreaArmyHp(false)))/std::max(1,target->calcAreaArmyHp(false));
        score+=static_cast<int>((240+VictoryAttackValue(defender))*hit.killChance);
        score-=static_cast<int>((UnitStrategicValue(army)+VictoryArmyValue(army)*2LL)*hit.deathChance);
        score+=CampaignTargetBonus(army,target->id);
        if(hit.counter==0&&hit.damage>1)score+=240;
        if(CongestedGroundExchange(source,army,target,hit))score=std::max(240LL,score);
        if(leavingRisk>0&&(mayAdvance||retreats)&&(!reliable||EnemyPowerAfterCapture(country,source->id,target->id)>0))
            score-=static_cast<long long>(safety.DepartureValue(source,army)*(retreats?1.0:hit.killChance));
        const int remaining=CombatMovementAfterAttack(army,target,army->movement,false,true);
        const auto captureOpportunity=captureOpportunities.find(army);
        if(captureOpportunity!=captureOpportunities.end()&&
           (remaining<captureOpportunity->second.cost||mayAdvance||retreats)) {
            // Do not spend the only arrival movement on ordinary combat while
            // a more valuable empty site is executable by this same unit.
            if(captureOpportunity->second.priority>0&&
               !(guaranteed&&mayAdvance&&StrategicSiteValue(target)>=captureOpportunity->second.priority)&&
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"
        this->analyseCompositePower();
        AIStrategy::BeginStrategicPlanning(curCountry);
        auto &screening=AIStrategy::BeginSafetyPlanning(curCountry);
        AIStrategy::BeginCampaign(curCountry);
        // Attacks move their own actor to the front. Restore defensive screens
        // at the existing end-of-actions stage instead of undoing each shot.
        if (AIStrategy::HasDefenseEmergency(curCountry)) {
            AIStrategy::BeginActionPlanning(curCountry);
            tacticalPlanningReady = true;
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
"######],
        after: r######"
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
            if (AIStrategy::ChooseGarrisonMove(curCountry,source,index,target)>0) {
                auto &guard=CActionAssist::Instance()->actionNode;
                guard={};guard.cardId=INVALID_CARD;guard.actionType=ActionNode::MOVE_NODE;
                guard.startAreaId=source;guard.targetAreaId=target;guard.armyIndex=index;
                this->action=true;
                return &guard;
            }
        }
        ActionNode assault{};
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r######"    }
    return false;
}

void CActionAI::moveAndAttack() {
    MAP_TIMING_SCOPE("ai-move");
    if (this->action || this->currentCountry == nullptr) return;
    CCountry *country = this->currentCountry;
    if (!tacticalPlanningReady) AIStrategy::BeginActionPlanning(country);
    tacticalPlanningReady = true;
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
"######],
        after: r######"    }
    return false;
}

void CActionAI::moveAndAttack() {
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"bool AIStrategy::CanStageOnAlliedArea(CArea *source,CArea *target,CArmy *army) {
    if(!source||!target||!army||!army->basicAbilities||!source->info.enable||source->info.sea||
       !target->info.enable||target->info.sea||!army->basicAbilities->canOccupy||army->IsNavy()||army->IsTransport())return false;
    CCountry *country=army->country?army->country:source->country;
    if(!IsDiplomacyAiControlled(country)||target->country==country||!AreDiplomaticAllies(country,target->country)||
       target->armyCount>0||target->armyDrafting||target->armyMovingIn||target->armyMovingToFront||
       !target->CanContainArmy(army)||IsConquestScenarioArmyMovementBlocked(army,source->id)||
       IsConquestScenarioArmyMovementBlocked(army,target->id))return false;
    const int count=g_Scene.GetNumAreas(),speed=std::max(0,army->basicAbilities->movement);
    if(speed<=0||source->id<0||target->id<0||source->id>=count||target->id>=count)return false;
    struct Flow { PlanningDependency dependency; std::vector<int> distance; };
    using Key=std::tuple<CCountry *,bool,int>;
    static std::map<Key,Flow> flows;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){flows.clear();epoch=PlanningEpoch();}
    const bool crossCountry=army->basicAbilities->crossCountry;
    const Key key(country,crossCountry,speed);
    auto found=flows.find(key);
    if(found==flows.end()) {
        // Forecasts query several countries and movement classes in one action.
        // Retain their fields together instead of evicting each other's dependencies.
        while(!flows.empty()&&(flows.size()>=64||(flows.size()+1)*static_cast<size_t>(count)>1048576))
            flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
"######],
        after: r######"bool AIStrategy::CanStageOnAlliedArea(CArea *source,CArea *target,CArmy *army) {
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
    auto found=flows.find(key);
    if(found==flows.end()) {
        // Forecasts query several countries and movement classes in one action.
        // Retain their fields together instead of evicting each other's dependencies.
        while(!flows.empty()&&(flows.size()>=64||(flows.size()+1)*static_cast<size_t>(count)>1048576))
            flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(key),std::tuple<>()).first;
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"                const int distance=node.first+cost;
                if(distance>=flow.distance[incoming])continue;
                flow.distance[incoming]=distance;pending.emplace(distance,incoming);
            }
        }
    }
    // Taking allied land must advance toward a reachable enemy, not harvest ally income.
    return flow.distance[target->id]<far&&flow.distance[target->id]<flow.distance[source->id];
}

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
"######],
        after: r######"                const int distance=node.first+cost;
                if(distance>=flow.distance[incoming])continue;
                flow.distance[incoming]=distance;pending.emplace(distance,incoming);
            }
        }
    }
    // Taking allied land must advance toward a reachable enemy, not harvest ally income.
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp",
        before: &[r######"    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,GetArmyTransitionMovementCost(army,from,target),transit);
}

bool AIStrategy::PlanningMoveContext::CanMoveToAdjacent(int from,int target,int entryCost,bool transit) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,entryCost,transit);
}

bool AIStrategy::PlanningMoveContext::CanTransitThrough(int target) {
    if(!ready||!aiControlled)return false;
    if(reader)reader->WatchTransit(target,attacker);
    CArea *area=g_Scene.GetArea(target);
    // Borrow allied land without stopping, merging stacks or changing its owner.
    return area&&area->info.enable&&!area->info.sea&&area->country!=attacker&&
        AreDiplomaticAllies(attacker,area->country)&&
        (area->armyCount==0||AreDiplomaticAllies(attacker,ResolveDiplomaticAreaTarget(area)))&&
        !IsConquestScenarioArmyMovementBlocked(army,target)&&AreaSupportsArmyKind(area,army);
}

bool AIStrategy::PlanningMoveContext::CanStopAt(int target) {
    if(!ready)return false;
    if(reader)reader->WatchTransit(target,source->country);
    CArea *targetArea=g_Scene.GetArea(target);
    if(!targetArea||!targetArea->info.enable)return false;
    if(reader&&attacker!=source->country)reader->WatchTransit(target,attacker);
    CCountry *targetOccupant=ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    const bool alliedStaging=CanStageOnAlliedArea(source,targetArea,army);
"######],
        after: r######"    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,GetArmyTransitionMovementCost(army,from,target),transit);
}

bool AIStrategy::PlanningMoveContext::CanMoveToAdjacent(int from,int target,int entryCost,bool transit) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,entryCost,transit);
}

bool AIStrategy::PlanningMoveContext::CanTransitThrough(int target) {
    auto &entry=DestinationFor(target);
    if(!(entry.known&2)){entry.transit=ComputeCanTransitThrough(target);entry.known|=2;}
    return entry.transit;
}

bool AIStrategy::PlanningMoveContext::ComputeCanTransitThrough(int target) {
    if(!ready||!aiControlled)return false;
    if(reader)reader->WatchTransit(target,attacker);
    CArea *area=g_Scene.GetArea(target);
    // Borrow allied land without stopping, merging stacks or changing its owner.
    return area&&area->info.enable&&!area->info.sea&&area->country!=attacker&&
        AreDiplomaticAllies(attacker,area->country)&&
        (area->armyCount==0||AreDiplomaticAllies(attacker,ResolveDiplomaticAreaTarget(area)))&&
        !IsConquestScenarioArmyMovementBlocked(army,target)&&AreaSupportsArmyKind(area,army);
}

bool AIStrategy::PlanningMoveContext::CanStopAt(int target) {
    auto &entry=DestinationFor(target);
    if(!(entry.known&1)){entry.stop=ComputeCanStopAt(target);entry.known|=1;}
    return entry.stop;
}

bool AIStrategy::PlanningMoveContext::ComputeCanStopAt(int target) {
    if(!ready)return false;
    if(reader)reader->WatchTransit(target,source->country);
    CArea *targetArea=g_Scene.GetArea(target);
    if(!targetArea||!targetArea->info.enable)return false;
    if(reader&&attacker!=source->country)reader->WatchTransit(target,attacker);
    CCountry *targetOccupant=ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    const bool alliedStaging=CanStageOnAlliedArea(source,targetArea,army);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"    }
    this->army[max] = nullptr;
    this->armyCount -= 1;
}

bool CArea::CanContainArmy(CArmy *armyIn) {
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
"######],
        after: r######"    }
    this->army[max] = nullptr;
    this->armyCount -= 1;
}

bool CArea::CanContainArmy(CArmy *armyIn) {
    return AreaSupportsArmyKind(this,armyIn)&&AreaCanAcceptArmyKind(this,armyIn->IsNavy());
}

bool AreaSupportsArmyKind(CArea *area,CArmy *armyIn) {
    // Transit may pass an allied garrison: terrain support is independent of free slots.
    if (armyIn == nullptr || !area->info.enable) return false;

    if (!area->info.sea && armyIn->IsNavy()) return false;

    if (area->info.sea && !armyIn->IsNavy() && !armyIn->HasCard(CARRIER) &&
        !(armyIn->basicAbilities != nullptr && armyIn->basicAbilities->CanSailWithoutTransport())) return false;
    return true;
}

bool AreaCanAcceptArmyKind(CArea *area, bool navy) {
    // Planning reuses this capacity only after accepting the destination's occupant.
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
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r######"}

void CObjectDef::SetDefaultList(ArmyDefList *given_list) {
    if (this->mapArmyDefList["others"] == nullptr){
        return;
    }
    given_list->def = this->mapArmyDefList["others"]->def;
    given_list->defByName = this->mapArmyDefList["others"]->defByName;
}

static ArmyDefList *FindArmyDefinitionList(CObjectDef *definitions, const std::string &key) {
    const auto exact = definitions->mapArmyDefList.find(key);
    if (exact != definitions->mapArmyDefList.end()) return exact->second;
    for (const auto &entry : definitions->mapArmyDefList) {
        const auto keys = ArmyCountryResourceKeys(entry.first.c_str());
        if (!keys.empty() && keys.front() == key) return entry.second;
    }
    return nullptr;
}

ArmyDef* CObjectDef::GetArmyDef(int armyType, const char *countryName) {
    auto findById = [armyType](ArmyDefList *list) -> ArmyDef* {
        if (list == nullptr) return nullptr;
        auto definition = list->def.find(armyType);
        return definition != list->def.end() ? definition->second : nullptr;
    };
    for (const auto &key : ArmyCountryResourceKeys(countryName)) {
        ArmyDef *definition = findById(FindArmyDefinitionList(this, key));
        if (definition != nullptr) return definition;
    }
    return findById(FindArmyDefinitionList(this, "others"));

}

ArmyDef* CObjectDef::GetArmyDefByName(const char *armyTypeName, const char *countryName) {
    if (armyTypeName == nullptr) {
        return this->GetArmyDef(INFANTRY, countryName);
    }
    const int runtimeType = ParseArmyTypeId(armyTypeName, false);
    auto findByName = [armyTypeName, runtimeType](ArmyDefList *list) -> ArmyDef* {
        if (list == nullptr) return nullptr;
        auto item = list->defByName.find(armyTypeName);
        if (item != list->defByName.end()) {
            return item->second;
        }
        const auto byId = list->def.find(runtimeType);
        return runtimeType >= 0 && byId != list->def.end() ? byId->second : nullptr;
    };
    for (const auto &key : ArmyCountryResourceKeys(countryName)) {
        ArmyDef *countryArmy = findByName(FindArmyDefinitionList(this, key));
        if (countryArmy != nullptr) return countryArmy;
    }
    return findByName(FindArmyDefinitionList(this, "others"));
}
"######],
        after: r######"}

void CObjectDef::SetDefaultList(ArmyDefList *given_list) {
    if (this->mapArmyDefList["others"] == nullptr){
        return;
    }
    given_list->def = this->mapArmyDefList["others"]->def;
    given_list->defByName = this->mapArmyDefList["others"]->defByName;
}

static std::pair<std::string,std::string> ArmyDefinitionCountryKeys(const char *country) {
    struct Entry { std::string country; std::pair<std::string,std::string> keys; bool occupied=false; };
    static thread_local Entry cache[128];
    if(!country)return {};
    unsigned hash=2166136261u;
    for(const unsigned char *p=reinterpret_cast<const unsigned char *>(country);*p;++p)
        hash=(hash^*p)*16777619u;
    auto &entry=cache[hash%128];
    if(!entry.occupied||entry.country!=country) {
        const auto keys=ArmyCountryResourceKeys(country);
        entry.country=country;
        entry.keys={keys.empty()?std::string{}:keys[0],keys.size()>1?keys[1]:std::string{}};
        entry.occupied=true;
    }
    // Return owned strings: nested fallback lookups may replace the same slot.
    // Only spelling is cached; every lookup still reads the live definition maps.
    return entry.keys;
}

static ArmyDefList *FindArmyDefinitionList(CObjectDef *definitions, const std::string &key) {
    const auto exact = definitions->mapArmyDefList.find(key);
    if (exact != definitions->mapArmyDefList.end()) return exact->second;
    for (const auto &entry : definitions->mapArmyDefList) {
        const auto keys = ArmyDefinitionCountryKeys(entry.first.c_str());
        if (!keys.first.empty() && keys.first == key) return entry.second;
    }
    return nullptr;
}

ArmyDef* CObjectDef::GetArmyDef(int armyType, const char *countryName) {
    auto findById = [armyType](ArmyDefList *list) -> ArmyDef* {
        if (list == nullptr) return nullptr;
        auto definition = list->def.find(armyType);
        return definition != list->def.end() ? definition->second : nullptr;
    };
    const auto keys=ArmyDefinitionCountryKeys(countryName);
    for (const auto *key : {&keys.first,&keys.second}) {
        if(key->empty())continue;
        ArmyDef *definition = findById(FindArmyDefinitionList(this, *key));
        if (definition != nullptr) return definition;
    }
    return findById(FindArmyDefinitionList(this, "others"));

}

ArmyDef* CObjectDef::GetArmyDefByName(const char *armyTypeName, const char *countryName) {
    if (armyTypeName == nullptr) {
        return this->GetArmyDef(INFANTRY, countryName);
    }
    const int runtimeType = ParseArmyTypeId(armyTypeName, false);
    auto findByName = [armyTypeName, runtimeType](ArmyDefList *list) -> ArmyDef* {
        if (list == nullptr) return nullptr;
        auto item = list->defByName.find(armyTypeName);
        if (item != list->defByName.end()) {
            return item->second;
        }
        const auto byId = list->def.find(runtimeType);
        return runtimeType >= 0 && byId != list->def.end() ? byId->second : nullptr;
    };
    const auto keys=ArmyDefinitionCountryKeys(countryName);
    for (const auto *key : {&keys.first,&keys.second}) {
        if(key->empty())continue;
        ArmyDef *countryArmy = findByName(FindArmyDefinitionList(this, *key));
        if (countryArmy != nullptr) return countryArmy;
    }
    return findByName(FindArmyDefinitionList(this, "others"));
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r######"    this->direction = 1.0;
    this->active = false;
    this->ResetMaxStrength(false);
    SimulationOnUnitSpawned(this);
}

void CArmy::ResetMaxStrength(bool keepHpValue) {
    if (this->country == nullptr || this->basicAbilities == nullptr || this->maxHp <= 0){
        return;
    }
    int tmpHpPercentage = GetArmyAbility(this->level)->maxHpPercentage;
    if (this->HasCard(COMMANDER)){
        CommanderAbility *commanderAbility = GetCommanderAbility(this->country->GetCommanderLevel());

        if (tmpHpPercentage < commanderAbility->armyAbility.maxHpPercentage){
            tmpHpPercentage = commanderAbility->armyAbility.maxHpPercentage;
        }
    }
    int tmpMaxHp = ((tmpHpPercentage + 100 ) * this->basicAbilities->hp) / 100;

    if (!keepHpValue){
       this->hp = (this->hp * tmpMaxHp ) / this->maxHp;
    }

    this->maxHp = tmpMaxHp;
    if (this->hp > this->maxHp){
        this->hp = this->maxHp;
    }
}

void CArmy::AddStrength(int HP) {
    const int before = this->hp;
    this->hp += HP;

    if ( this->hp >  this->GetMaxStrength()){
        this->hp = this->GetMaxStrength();
    }
    if (this->hp != before) AIStrategy::PlanningArmyChanged(this);
"######],
        after: r######"    this->direction = 1.0;
    this->active = false;
    this->ResetMaxStrength(false);
    SimulationOnUnitSpawned(this);
}

void CArmy::ResetMaxStrength(bool keepHpValue) {
    if (this->country == nullptr || this->basicAbilities == nullptr || this->maxHp <= 0){
        return;
    }
    const int previousHp=this->hp,previousMaxHp=this->maxHp;
    int tmpHpPercentage = GetArmyAbility(this->level)->maxHpPercentage;
    if (this->HasCard(COMMANDER)){
        CommanderAbility *commanderAbility = GetCommanderAbility(this->country->GetCommanderLevel());

        if (tmpHpPercentage < commanderAbility->armyAbility.maxHpPercentage){
            tmpHpPercentage = commanderAbility->armyAbility.maxHpPercentage;
        }
    }
    int tmpMaxHp = ((tmpHpPercentage + 100 ) * this->basicAbilities->hp) / 100;

    if (!keepHpValue){
       this->hp = (this->hp * tmpMaxHp ) / this->maxHp;
    }

    this->maxHp = tmpMaxHp;
    if (this->hp > this->maxHp){
        this->hp = this->maxHp;
    }
    if(this->hp!=previousHp||this->maxHp!=previousMaxHp)AIStrategy::PlanningArmyChanged(this);
}

void CArmy::AddStrength(int HP) {
    const int before = this->hp;
    this->hp += HP;

    if ( this->hp >  this->GetMaxStrength()){
        this->hp = this->GetMaxStrength();
    }
    if (this->hp != before) AIStrategy::PlanningArmyChanged(this);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r######"    int exp_needs[4] = {90,150,200,300};

    if ( this->exp < (exp_needs[this->level] * this->maxHp / 100) )return;
    this->exp -= exp_needs[this->level];
    this->Upgrade();
    PlayGameSE(LV_UP_WAV);
}

void CArmy::Upgrade() {
    if ( this->level != MAX_ARMY_LEVEL ) {
        this->level += 1;
        this->AddStrength(GetArmyAbility(this->level)->instantRecovery);
        this->ResetMaxStrength(false);
    }
}

void CArmy::SetMorale(int Morale) {
    this->morale = Morale;
    if (this->morale != MORALE_HIGH ){
        this->moraleUpTurn = 0;
    }
}
"######],
        after: r######"    int exp_needs[4] = {90,150,200,300};

    if ( this->exp < (exp_needs[this->level] * this->maxHp / 100) )return;
    this->exp -= exp_needs[this->level];
    this->Upgrade();
    PlayGameSE(LV_UP_WAV);
}

void CArmy::Upgrade() {
    if ( this->level != MAX_ARMY_LEVEL ) {
        AIStrategy::PlanningArmyChanged(this);
        this->level += 1;
        this->AddStrength(GetArmyAbility(this->level)->instantRecovery);
        this->ResetMaxStrength(false);
    }
}

void CArmy::SetMorale(int Morale) {
    const int previousMorale=this->morale,previousTurns=this->moraleUpTurn;
    this->morale = Morale;
    if (this->morale != MORALE_HIGH ){
        this->moraleUpTurn = 0;
    }
    if(this->morale!=previousMorale||this->moraleUpTurn!=previousTurns)AIStrategy::PlanningArmyChanged(this);
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameState.cpp",
        before: &[r######"    PublishDiplomacySelection(Areaid);
    PlayGameSE(SELECT_WAV);
}

void CGameState::ShowDefeated(struct CCountry *defeatedCountry) {
    if (this->guiDefeated == nullptr) {
        return;
    }
    GUIManager::Instance()->MoveToFront(this->guiDefeated);
    this->guiDefeated->ShowDefeated(defeatedCountry);

}

void CGameState::UpdateAIProgress() {
    if (this->guiaiProgress == nullptr) {
        return;
    }
    CCountry *country = g_GameManager.GetCurCountry();
    if (country == nullptr) {
        this->guiaiProgress->Hide();
"######],
        after: r######"    PublishDiplomacySelection(Areaid);
    PlayGameSE(SELECT_WAV);
}

void CGameState::ShowDefeated(struct CCountry *defeatedCountry) {
    if (this->guiDefeated == nullptr) {
        return;
    }
    GUIManager::Instance()->MoveToFront(this->guiDefeated);
    this->guiDefeated->ShowDefeated(defeatedCountry);
    if(this->guiDefeated->flags&GUIElement::SHOWN)
        WriteNativeLog("AiDialog","defeated shown country=%s",defeatedCountry?defeatedCountry->id:"");

}

void CGameState::UpdateAIProgress() {
    if (this->guiaiProgress == nullptr) {
        return;
    }
    CCountry *country = g_GameManager.GetCurCountry();
    if (country == nullptr) {
        this->guiaiProgress->Hide();
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CGameState.cpp",
        before: &[r######"    PlayGameSE(POP_WAV);
}

void CGameState::ShowDialogue(const char *dialogueString, const char *commander, bool left) {

    if (SimulationIsActive() || g_autoPlayDelegated || (IsGameplaySpectator() && !g_GameManager.result)) {
        return;
    }
    if (this->guiDialogue != nullptr){
        this->guiDialogue->ShowDlg(dialogueString, commander, left);
    }
}

bool CGameState::GUIDIButtonCheck(const Event *event) {
    if (event->info.gui.ptr != GameButtonDI){
        return false;
    }

    return true;

"######],
        after: r######"    PlayGameSE(POP_WAV);
}

void CGameState::ShowDialogue(const char *dialogueString, const char *commander, bool left) {

    if (SimulationIsActive() || g_autoPlayDelegated || (IsGameplaySpectator() && !g_GameManager.result)) {
        return;
    }
    if (this->guiDialogue != nullptr){
        this->guiDialogue->ShowDlg(dialogueString, commander, left);
        if(this->guiDialogue->flags&GUIElement::SHOWN)WriteNativeLog("AiDialog","dialogue shown");
    }
}

bool CGameState::GUIDIButtonCheck(const Event *event) {
    if (event->info.gui.ptr != GameButtonDI){
        return false;
    }

    return true;

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r######"
    if (g_aiTurnWatchdog.pending) {
        CountryAction stalledAction = g_aiTurnWatchdog.pendingAction;
        std::uint64_t currentState = CaptureAiActionState(Country, stalledAction);
        bool madeProgress = currentState != g_aiTurnWatchdog.stateBeforeAction;
        const bool moved = stalledAction.actionType == CountryAction::MOVE_ACTION;
        AIStrategy::PlanningAreaChanged(stalledAction.startAreaId, moved);
        AIStrategy::PlanningAreaChanged(stalledAction.targetAreaId, moved);
        g_aiTurnWatchdog.pending = false;
        AIStrategy::CampaignActionSettled(Country);
        const bool modelAction = LlmActionFinished(madeProgress);
        if (!madeProgress && modelAction) return;
        if (!madeProgress) {
            WriteNativeLog("AI", "no-progress action country=%s idx=%d type=%d start=%d target=%d army=%d",
                           Country->id, this->currentCountryIndex,
                           static_cast<int>(stalledAction.actionType),
                           stalledAction.startAreaId, stalledAction.targetAreaId,
                           stalledAction.armyIndex);
            if (SkipStalledUnitAction(Country, stalledAction)) {
                g_aiTurnWatchdog.dispatchedActions++;
"######],
        after: r######"
    if (g_aiTurnWatchdog.pending) {
        CountryAction stalledAction = g_aiTurnWatchdog.pendingAction;
        std::uint64_t currentState = CaptureAiActionState(Country, stalledAction);
        bool madeProgress = currentState != g_aiTurnWatchdog.stateBeforeAction;
        const bool moved = stalledAction.actionType == CountryAction::MOVE_ACTION;
        AIStrategy::PlanningAreaChanged(stalledAction.startAreaId, moved);
        AIStrategy::PlanningAreaChanged(stalledAction.targetAreaId, moved);
        g_aiTurnWatchdog.pending = false;
        AIStrategy::CampaignActionSettled(Country);
        AIStrategy::GroundActionSettled(Country,stalledAction,madeProgress);
        const bool modelAction = LlmActionFinished(madeProgress);
        if (!madeProgress && modelAction) return;
        if (!madeProgress) {
            WriteNativeLog("AI", "no-progress action country=%s idx=%d type=%d start=%d target=%d army=%d",
                           Country->id, this->currentCountryIndex,
                           static_cast<int>(stalledAction.actionType),
                           stalledAction.startAreaId, stalledAction.targetAreaId,
                           stalledAction.armyIndex);
            if (SkipStalledUnitAction(Country, stalledAction)) {
                g_aiTurnWatchdog.dispatchedActions++;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r######"    g_aiTurnWatchdog.pending = true;
    g_aiTurnWatchdog.dispatchedActions++;
    switch (Action.actionType) {
        case CountryAction::MOVE_ACTION: ++g_aiTurnWatchdog.moves; break;
        case CountryAction::ATTACK_ACTION: ++g_aiTurnWatchdog.attacks; break;
        case CountryAction::CARD_ACTION: ++g_aiTurnWatchdog.cards; break;
        case CountryAction::INACTIVATE_ACTION: ++g_aiTurnWatchdog.rests; break;
        case CountryAction::MOVE_FRONT_ACTION: ++g_aiTurnWatchdog.formations; break;
        default: break;
    }
    Country->Action(Action);
}

void CGameManager::setGameGivenResult(bool ifWin) {
    this->result = true;
    this->resultWin = ifWin;
    ResetLlmBattle();
}

void CGameManager::ClearBattle() {
"######],
        after: r######"    g_aiTurnWatchdog.pending = true;
    g_aiTurnWatchdog.dispatchedActions++;
    switch (Action.actionType) {
        case CountryAction::MOVE_ACTION: ++g_aiTurnWatchdog.moves; break;
        case CountryAction::ATTACK_ACTION: ++g_aiTurnWatchdog.attacks; break;
        case CountryAction::CARD_ACTION: ++g_aiTurnWatchdog.cards; break;
        case CountryAction::INACTIVATE_ACTION: ++g_aiTurnWatchdog.rests; break;
        case CountryAction::MOVE_FRONT_ACTION: ++g_aiTurnWatchdog.formations; break;
        default: break;
    }
    AIStrategy::GroundActionStarted(Country,Action);
    Country->Action(Action);
}

void CGameManager::setGameGivenResult(bool ifWin) {
    this->result = true;
    this->resultWin = ifWin;
    ResetLlmBattle();
}

void CGameManager::ClearBattle() {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnBegin.cpp",
        before: &[r######"#include "easytech.h"
#include "../GameplayRules.h"
#include "../LlmCommander.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../NativeLog.h"
#include "../UnitMaintenance.h"
#include "../../simulation/SimulationRuntime.h"

void CGameManager::TurnBegin() {
    CCountry *pCountry = this->GetCurCountry();

    if (pCountry == nullptr) {
        WriteNativeLog("Turn", "begin skipped null country idx=%d round=%d",
                       this->currentCountryIndex, this->currentTurnNumMinusOne + 1);
        return;
    }
    WriteNativeLog("Turn", "begin country=%s idx=%d ai=%d round=%d",
"######],
        after: r######"#include "easytech.h"
#include "../GameplayRules.h"
#include "../LlmCommander.h"
#include "../AndroidOverlayBridge.h"
#include "../ConquestScenarioEvents.h"
#include "../NativeLog.h"
#include "../UnitMaintenance.h"
#include "../../simulation/SimulationRuntime.h"
#include "../ai/AICampaign.h"

void CGameManager::TurnBegin() {
    CCountry *pCountry = this->GetCurCountry();

    if (pCountry == nullptr) {
        WriteNativeLog("Turn", "begin skipped null country idx=%d round=%d",
                       this->currentCountryIndex, this->currentTurnNumMinusOne + 1);
        return;
    }
    WriteNativeLog("Turn", "begin country=%s idx=%d ai=%d round=%d",
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnBegin.cpp",
        before: &[r######"                       : static_cast<CGameState *>(CStateManager::Instance()->GetStatePtr(GAME));
    bool showOriginalRoundStart = !pCountry->ai && this->gameMode != CGameManager::TUTORIAL &&
                                  game != nullptr && game->guiBegin != nullptr;
    if (showOriginalRoundStart) {
        BeginWarEventNoticeDeferral();
    }
    NotifyConquestScenarioCountryTurnStart(pCountry);
    CheckConquestScenarioStateEvents();

    this->AIAction = false;
    pCountry->TurnBegin();
    // Local construction competes with recruitment and combat supplies in the AI budget.
    ApplyConquestScenarioTurnEvents(pCountry);
    CheckConquestScenarioStateEvents();
    if (pCountry->ai) {
        StopGameSE();

        if (game != nullptr && game->guiaiProgress != nullptr) {
            game->guiaiProgress->Show();
        }
"######],
        after: r######"                       : static_cast<CGameState *>(CStateManager::Instance()->GetStatePtr(GAME));
    bool showOriginalRoundStart = !pCountry->ai && this->gameMode != CGameManager::TUTORIAL &&
                                  game != nullptr && game->guiBegin != nullptr;
    if (showOriginalRoundStart) {
        BeginWarEventNoticeDeferral();
    }
    NotifyConquestScenarioCountryTurnStart(pCountry);
    CheckConquestScenarioStateEvents();

    this->AIAction = false;
    AIStrategy::ObserveGroundEconomy();
    pCountry->TurnBegin();
    // Local construction competes with recruitment and combat supplies in the AI budget.
    ApplyConquestScenarioTurnEvents(pCountry);
    CheckConquestScenarioStateEvents();
    if (pCountry->ai) {
        StopGameSE();

        if (game != nullptr && game->guiaiProgress != nullptr) {
            game->guiaiProgress->Show();
        }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r######"#include "../AllianceIdentity.h"
#include "easytech.h"
#include "../MapSaveVersion.h"
#include <cstring>
#include "easytech/WorldWrap.h"
#include "../MapStreaming.h"
#include "../NativeLog.h"
#include "../GameplayRules.h"
#include "../UnitMaintenance.h"
#include "../../simulation/SimulationRuntime.h"

namespace {

struct ScenarioGlobalRules {
    int worldWrap = 0;
    int maintenanceMoneyEnabled = 0;
    int maintenanceMoneyRate = 10;
    int maintenanceIndustryEnabled = 0;
    int maintenanceIndustryRate = 10;
};
"######],
        after: r######"#include "../AllianceIdentity.h"
#include "easytech.h"
#include "../MapSaveVersion.h"
#include <cstring>
#include "easytech/WorldWrap.h"
#include "../MapStreaming.h"
#include "../NativeLog.h"
#include "../GameplayRules.h"
#include "../UnitMaintenance.h"
#include "../../simulation/SimulationRuntime.h"
#include "../ai/AICampaign.h"

namespace {

struct ScenarioGlobalRules {
    int worldWrap = 0;
    int maintenanceMoneyEnabled = 0;
    int maintenanceMoneyRate = 10;
    int maintenanceIndustryEnabled = 0;
    int maintenanceIndustryRate = 10;
};
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r######"
                } else if (!strcmp(Name, "dialogue")) {

                    for (TiXmlElement *DialogElement = ListElement->FirstChildElement();
                         DialogElement !=nullptr; DialogElement = DialogElement->NextSiblingElement()) {
                        this->dialogueList.push_back(ParseDialogue(DialogElement));
                    }
                }
            }

            for (int countryIndex = 0; countryIndex < this->GetNumCountries(); countryIndex++) {
                CCountry *country = this->GetCountryByIndex(countryIndex);
                if (country != nullptr && country->defeatType == CORE && country->IfAllCoreTerritoryLost()) {
                    country->defeatType = LAND;
                    WriteNativeLog("LoadBattle", "country=%s core defeat rule downgraded to land", country->id);
                }
            }
        }
    } else {
        WriteNativeLog("LoadBattle", "xml load failed file=%s path=%s", FileName, BattlePath);
"######],
        after: r######"
                } else if (!strcmp(Name, "dialogue")) {

                    for (TiXmlElement *DialogElement = ListElement->FirstChildElement();
                         DialogElement !=nullptr; DialogElement = DialogElement->NextSiblingElement()) {
                        this->dialogueList.push_back(ParseDialogue(DialogElement));
                    }
                }
            }

            AIStrategy::CaptureGroundOrigins();
            for (int countryIndex = 0; countryIndex < this->GetNumCountries(); countryIndex++) {
                CCountry *country = this->GetCountryByIndex(countryIndex);
                if (country != nullptr && country->defeatType == CORE && country->IfAllCoreTerritoryLost()) {
                    country->defeatType = LAND;
                    WriteNativeLog("LoadBattle", "country=%s core defeat rule downgraded to land", country->id);
                }
            }
        }
    } else {
        WriteNativeLog("LoadBattle", "xml load failed file=%s path=%s", FileName, BattlePath);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r######"int GetAreaEntryMovementCost(int areaId) {
    return areaId >= 0 && areaId < static_cast<int>(AreaEntryMovementCosts.size())
        ? AreaEntryMovementCosts[areaId] : 1;
}
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId) {
    const auto found = AreaDirectionalMovementCosts.find({fromAreaId, toAreaId});
    return found != AreaDirectionalMovementCosts.end() ? found->second : GetAreaEntryMovementCost(toAreaId);
}

int GetArmyTransitionMovementCost(const CArmy *army, int fromAreaId, int toAreaId) {
    return army != nullptr && army->basicAbilities != nullptr && army->basicAbilities->crossCountry
        ? 1 : GetAreaTransitionMovementCost(fromAreaId, toAreaId);
}

static void LoadDirectionalMovementCosts(int toAreaId, const char *text, int areaCount) {
    if (text == nullptr) return;
    while (*text != '\0') {
        char *end = nullptr;
        const long from = std::strtol(text, &end, 10);
        if (end == text || *end != ':') break;
"######],
        after: r######"int GetAreaEntryMovementCost(int areaId) {
    return areaId >= 0 && areaId < static_cast<int>(AreaEntryMovementCosts.size())
        ? AreaEntryMovementCosts[areaId] : 1;
}
int GetAreaTransitionMovementCost(int fromAreaId, int toAreaId) {
    const auto found = AreaDirectionalMovementCosts.find({fromAreaId, toAreaId});
    return found != AreaDirectionalMovementCosts.end() ? found->second : GetAreaEntryMovementCost(toAreaId);
}

int GetArmyTransitionMovementCost(const CArmy *army, int fromAreaId, int toAreaId) {
    // Edge cost is independent of the current turn's remaining movement/active flag.
    return army != nullptr && army->basicAbilities != nullptr && army->basicAbilities->crossCountry
        ? 1 : GetAreaTransitionMovementCost(fromAreaId, toAreaId);
}

static void LoadDirectionalMovementCosts(int toAreaId, const char *text, int areaCount) {
    if (text == nullptr) return;
    while (*text != '\0') {
        char *end = nullptr;
        const long from = std::strtol(text, &end, 10);
        if (end == text || *end != ':') break;
"######,
    },
    
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGroundDoctrine.cpp",
        before: &[],
        after: r######"#include "easytech.h"
#include "AICampaign.h"
#include "AIStrategy.h"
#include "AIPlanningCache.h"
#include "../DiplomacySystem.h"
#include "../NativeAdjacency.h"
#include "../../simulation/SimulationRuntime.h"
#include <algorithm>
#include <cmath>
#include <cstring>
#include <climits>

namespace AIStrategy {
namespace {
int Round() { return g_GameManager.currentTurnNumMinusOne+1; }
int HomelandValue(CArea *area) {
    if(!area||!area->info.enable)return 0;
    return area->info.areaType==CAPITAL?6000:area->info.areaType==LARGE_CITY?4000:area->info.areaType==PORT?2400:
        area->info.constructionType==INDUSTRY?3200:area->info.constructionType==AIRPORT?2400:
        area->info.areaType==NORMAL_CITY?2000:area->GetIndustry()>0?1600:area->info.sea?120:240;
}
CCountry *priorityOwner=nullptr,*priorityEnemy=nullptr;
int enemyPriority=0;
std::vector<int> priorities;
PlanningDependency priorityDependency;

void RecoverScenarioOrigins() {
    bool missing=false;
    for(CCountry *country:g_GameManager.allCountry)missing|=!longCampaigns[country->id].ground.originsKnown;
    if(!missing)return;
    TiXmlDocument doc(GetPath(SimulationScenarioPath(g_GameManager.battleFileName),nullptr));
    if(!doc.LoadFile(TIXML_ENCODING_UNKNOWN))return;
    auto battle=doc.FirstChildElement("battle");if(!battle)return;
    std::map<int,CCountry *> original;
    for(auto list=battle->FirstChildElement();list;list=list->NextSiblingElement()) {
        const char *name=list->Attribute("name");if(!name||std::strcmp(name,"area"))continue;
        for(auto area=list->FirstChildElement();area;area=area->NextSiblingElement()) {
            int id=0;area->QueryIntAttribute("id",&id);
            const char *owner=area->Attribute("country");
            if(id>=0&&id<g_Scene.GetNumAreas())original[id]=owner?g_GameManager.FindCountry(owner):nullptr;
        }
    }
    for(CCountry *country:g_GameManager.allCountry) {
        auto &memory=longCampaigns[country->id].ground;if(memory.originsKnown)continue;
        for(const auto &entry:original)if(entry.second==country)
            memory.homeland.emplace(entry.first,HomelandValue(g_Scene.GetArea(entry.first)));
        memory.originsKnown=true;
    }
}
bool Integer(TiXmlElement *e,const char *name,int &value,int low,int high) {
    const char *text=e->Attribute(name);if(!text||!*text)return false;
    bool negative=*text=='-';if(negative)++text;if(!*text)return false;
    long long number=0;
    for(;*text;++text){if(*text<'0'||*text>'9'||number>INT_MAX)return false;number=number*10+*text-'0';}
    if(negative)number=-number;if(number<low||number>high)return false;value=static_cast<int>(number);return true;
}
}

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
    if(priorityOwner==country&&priorityDependency.Valid())return;
    PlanningReadScope read(priorityDependency);WatchPlanningGoals();WatchPlanningRules();
    priorityOwner=country;priorityEnemy=nullptr;enemyPriority=0;priorities.assign(g_Scene.GetNumAreas(),0);
    if(!country)return;
    const auto &memory=longCampaigns[country->id].ground;
    std::map<CCountry *,long long> lost;
    long long total=0,missing=0;bool coreLost=false;
    for(const auto &home:memory.homeland) {
        total+=home.second;CArea *area=g_Scene.GetArea(home.first);
        if(area&&area->info.enable&&IsEnemy(country,area)) {
            missing+=home.second;lost[area->country]+=home.second;coreLost|=home.second>=2000;
            priorities[home.first]=home.second;
        }
    }
    if(coreLost||(missing>0&&missing*5>=total)) {
        long long greatest=0;
        for(CCountry *enemy:g_GameManager.allCountry)if(lost[enemy]>greatest) {
            greatest=lost[enemy];priorityEnemy=enemy;enemyPriority=2;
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
    auto &memory=longCampaigns[country->id].ground;
    if(memory.actionRound!=Round()){memory.groundTargets.clear();memory.actionRound=Round();}
    if(action.actionType==CountryAction::ATTACK_ACTION&&memory.groundActionPending)
        memory.groundTargets.insert(action.targetAreaId);
    memory.groundActionPending=false;
    if(action.actionType==CountryAction::CARD_ACTION&&
       (action.cardId==AIR_STRIKE_CARD||action.cardId==BOMBER_CARD))memory.airStrikeRound=Round();
}
void GroundActionStarted(CCountry *country,const CountryAction &action) {
    if(!country)return;
    auto &memory=longCampaigns[country->id].ground;memory.groundActionPending=false;
    if(action.actionType!=CountryAction::ATTACK_ACTION)return;
    CArea *source=g_Scene.GetArea(action.startAreaId);
    CArmy *army=source&&action.armyIndex>=0&&action.armyIndex<source->armyCount?source->GetArmy(action.armyIndex):nullptr;
    memory.groundActionPending=army&&IsLandCombat(army);
}
bool GroundFoughtHere(CCountry *country,int area) {
    const auto &memory=longCampaigns[country->id].ground;
    return memory.actionRound==Round()&&memory.groundTargets.count(area)!=0;
}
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
    return true;
}
}
"######,
    },
];
