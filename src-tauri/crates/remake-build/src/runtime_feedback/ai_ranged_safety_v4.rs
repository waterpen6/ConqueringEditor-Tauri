use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r#####"        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIGoals.cpp
        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
"#####],
        after: r#####"        code/ai/AIPlans.cpp
        code/ai/AIOperations.cpp
        code/ai/AIGoals.cpp
        code/ai/AIRangedSafety.cpp
        code/ai/AIPlanSave.cpp
        code/ai/CActionAssistUnits.cpp
        code/ai/CActionAssistBuyCard.cpp
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "easytech.h"
#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "AIGoals.h"
#include "AIOperations.h"
"#####],
        after: r#####"#include "easytech.h"
#include "../ArmyTraits.h"
#include "AIStrategy.h"
#include "AIRangedSafety.h"
#include "AIPlans.h"
#include "AIGoals.h"
#include "AIOperations.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

namespace AIStrategy {
PlanningScope::PlanningScope() {
    if (g_planningDepth++ == 0) {
        g_planningMaintenance.clear();
"#####],
        after: r#####"}

namespace AIStrategy {
namespace { RangedSafety rangedSafety; }
PlanningScope::PlanningScope() {
    if (g_planningDepth++ == 0) {
        g_planningMaintenance.clear();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
        mutableArmy->IsTransport()) return false;
    return army->basicAbilities->id == ROCKET ||
           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE ||
           army->basicAbilities->UsesCombatRadius();
}
"#####],
        after: r#####"    if (mutableArmy == nullptr || mutableArmy->basicAbilities == nullptr ||
        mutableArmy->IsTransport()) return false;
    return army->basicAbilities->id == ROCKET ||
           army->basicAbilities->attackClass == ARMY_ATTACK_ROCKET ||
           army->basicAbilities->targetingMode == ARMY_TARGET_RANGE ||
           army->basicAbilities->UsesCombatRadius();
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (kill) score += 240 + VictoryAttackValue(defender);
    if (!survives) score -= 300 + UnitStrategicValue(army) + VictoryArmyValue(army) * 2;
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    if (position == source && forecast.counter > 0) {
        const int stationed = AreaPower(source);
        const int lostPower = static_cast<int>(ArmyPower(army) *
"#####],
        after: r#####"    if (kill) score += 240 + VictoryAttackValue(defender);
    if (!survives) score -= 300 + UnitStrategicValue(army) + VictoryArmyValue(army) * 2;
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    if (IsRemote(army)) {
        CArmy *removed = target->armyCount == 1 && CanGuaranteeKill(army, position, defender, target) ? defender : nullptr;
        // Spending the last movement on harmless fire must not hide next-turn contact losses.
        score -= rangedSafety.Risk(position, army, nullptr, nullptr, removed) * 6;
    }
    if (position == source && forecast.counter > 0) {
        const int stationed = AreaPower(source);
        const int lostPower = static_cast<int>(ArmyPower(army) *
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"int DepartureRisk(CArea *source, CArmy *army) {
    const int remaining = AreaPower(source, army);
    return std::max(0, DefenseLossValue(source->country, source, remaining) -
            DefenseLossValue(source->country, source, remaining + ArmyPower(army)));
}

int HoldValue(CArea *area, CArmy *army) {
"#####],
        after: r#####"int DepartureRisk(CArea *source, CArmy *army) {
    const int remaining = AreaPower(source, army);
    return std::max(0, DefenseLossValue(source->country, source, remaining) -
            DefenseLossValue(source->country, source, remaining + ArmyPower(army))) +
            rangedSafety.DepartureValue(source, army);
}

int HoldValue(CArea *area, CArmy *army) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    int score = -30 - movementCost * 20 - DepartureRisk(source, army);
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += 120 + AreaObjectiveValue(country, target) +
                std::min(500LL, (std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL) * 3);
"#####],
        after: r#####"    const int ownPower = ArmyPower(army);
    const int defenders = AreaPower(target);
    const int threat = IncomingPower(country, target);
    int score = -30 - movementCost * 20 - DepartureRisk(source, army) + rangedSafety.MoveValue(source, target, army);
    if (!IsFriendly(country, target) && army->basicAbilities->canOccupy)
        score += 120 + AreaObjectiveValue(country, target) +
                std::min(500LL, (std::max(0, target->GetRealTax()) * 2LL + std::max(0, target->GetIndustry()) * 3LL) * 3);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        if (sourceDanger > 0 && threat <= defenders) score += std::min(800, sourceDanger * 2);
    }
    if (IsLowHealth(army, IsHighValue(army) ? 0.5f : 0.25f) &&
        target->country == country && threat <= defenders) {
"#####],
        after: r#####"    if (IsRemote(army)) {
        if (threat > defenders) score -= std::min(650, threat - defenders);
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        const int targetDanger = std::max(0, threat - defenders);
        if (sourceDanger > targetDanger) score += std::min(800, (sourceDanger - targetDanger) * 2);
    }
    if (IsLowHealth(army, IsHighValue(army) ? 0.5f : 0.25f) &&
        target->country == country && threat <= defenders) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"
void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
"#####],
        after: r#####"
void BeginActionPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-tactics");
    rangedSafety.Reset(country);
    g_tacticalAttacks.clear();
    g_firingPositions.clear();
    g_tacticalEnemies.clear();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"#include "CountryDisplayName.h"
#include "ConquestScenarioEvents.h"
#include "ai/AIStrategy.h"
#include <algorithm>
#include <cstdint>
#include <map>
"#####],
        after: r#####"#include "CountryDisplayName.h"
#include "ConquestScenarioEvents.h"
#include "ai/AIStrategy.h"
#include "ai/AIRangedSafety.h"
#include <algorithm>
#include <cstdint>
#include <map>
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"}
struct View {
    CCountry *country;std::vector<unsigned char> visible;std::vector<std::string> definitions;
    bool ahead;std::vector<int> observed;
    explicit View(CCountry *c,bool planningAhead=false):country(c),visible(Visibility(c)),ahead(planningAhead){}
    int StrategicValue(CArea *a){return std::max(0,CActionAssist::Instance()->calcAreaValue(a)-LlmAreaPriority(a));}
    int Definition(ArmyDef *d){const auto value=Def(d);auto i=std::find(definitions.begin(),definitions.end(),value);if(i!=definitions.end())return static_cast<int>(i-definitions.begin());definitions.push_back(value);return static_cast<int>(definitions.size()-1);}
    std::string LegalCards(int target,int unit=-1){
"#####],
        after: r#####"}
struct View {
    CCountry *country;std::vector<unsigned char> visible;std::vector<std::string> definitions;
    bool ahead;std::vector<int> observed;AIStrategy::RangedSafety safety;
    explicit View(CCountry *c,bool planningAhead=false):country(c),visible(Visibility(c)),ahead(planningAhead){safety.Reset(c,visible);}
    int StrategicValue(CArea *a){return std::max(0,CActionAssist::Instance()->calcAreaValue(a)-LlmAreaPriority(a));}
    int Definition(ArmyDef *d){const auto value=Def(d);auto i=std::find(definitions.begin(),definitions.end(),value);if(i!=definitions.end())return static_cast<int>(i-definitions.begin());definitions.push_back(value);return static_cast<int>(definitions.size()-1);}
    std::string LegalCards(int target,int unit=-1){
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"        }o<<"],\"nextAfter\":"<<(end<a->armyCount?end-1:-1)<<",\"legalCards\":{";bool comma=false;
        for(int i=after+1;i<end;++i){auto u=a->GetArmy(i);if(!u||u->country!=country)continue;
            if(comma)o<<',';comma=true;o<<J(LlmUnitId(u))<<':'<<LegalCards(a->id,i);
        }o<<"}}";return o.str();
    }
    std::string Links(CArea *a,int after=-1){
        std::ostringstream o;o<<"{\"rows\":[";int total=g_Scene.GetNumAdjacentAreas(a->id),end=std::min(total,after+1+48);
"#####],
        after: r#####"        }o<<"],\"nextAfter\":"<<(end<a->armyCount?end-1:-1)<<",\"legalCards\":{";bool comma=false;
        for(int i=after+1;i<end;++i){auto u=a->GetArmy(i);if(!u||u->country!=country)continue;
            if(comma)o<<',';comma=true;o<<J(LlmUnitId(u))<<':'<<LegalCards(a->id,i);
        }o<<"},\"contactSafety\":{";comma=false;
        for(int i=after+1;i<end;++i){auto u=a->GetArmy(i);if(!u||u->country!=country||!AIStrategy::IsRemote(u))continue;
            if(comma)o<<',';comma=true;o<<J(LlmUnitId(u))<<":{"<<SafetyFields(a,u)<<",\"threats\":[";
            bool first=true;for(const auto &enemy:safety.Contacts(a->id)){
                if(!first)o<<',';first=false;observed.push_back(enemy.source->id);observed.push_back(enemy.position->id);
                o<<"{\"from\":"<<enemy.source->id<<",\"unit\":"<<J(LlmUnitId(enemy.army))<<",\"def\":"<<Definition(enemy.army->basicAbilities)
                 <<",\"hp\":"<<enemy.army->hp<<",\"approach\":"<<enemy.position->id<<",\"remaining\":"<<enemy.movement<<'}';
            }o<<"]}";
        }o<<"},\"frontUnit\":"<<J(LlmUnitId(a->GetArmy(0)))<<'}';return o.str();
    }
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
    }
    std::string MoveSafety(CArea *target,CArmy *army){
        std::ostringstream out;
        if(AIStrategy::IsRemote(army))out<<','<<SafetyFields(target,army);
        else if(target->country==country&&!army->IsTransport()){
            out<<",\"screenEffects\":[";bool comma=false;
            for(int i=0;i<target->armyCount;++i){auto remote=target->GetArmy(i);if(!AIStrategy::IsRemote(remote))continue;
                const int before=safety.Damage(target,remote),after=safety.Damage(target,remote,army);
                if(comma)out<<',';comma=true;out<<'['<<J(LlmUnitId(remote))<<','<<before<<','<<after<<']';
            }out<<']';
        }
        return out.str();
    }
    std::string Links(CArea *a,int after=-1){
        std::ostringstream o;o<<"{\"rows\":[";int total=g_Scene.GetNumAdjacentAreas(a->id),end=std::min(total,after+1+48);
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"                if(!attack&&!move)continue;
                if(count==48){more=true;break;}
                if(count)out<<',';
                out<<"{\"target\":"<<id<<",\"attack\":"<<(attack?"true":"false")<<",\"moveCost\":"<<(move?g_Scene.GetMoveDistance(a->id,id,index):-1)<<'}';
                ++count;cursor=id;
            }
            out<<"],\"nextAfter\":"<<(more?cursor:-1)<<'}';return out.str();
"#####],
        after: r#####"                if(!attack&&!move)continue;
                if(count==48){more=true;break;}
                if(count)out<<',';
                out<<"{\"target\":"<<id<<",\"attack\":"<<(attack?"true":"false")<<",\"moveCost\":"<<(move?g_Scene.GetMoveDistance(a->id,id,index):-1);
                if(move)out<<MoveSafety(target,army);
                if(attack)out<<",\"frontAfterAttack\":"<<J(LlmUnitId(army));
                out<<'}';
                ++count;cursor=id;
            }
            out<<"],\"nextAfter\":"<<(more?cursor:-1)<<'}';return out.str();
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"            const bool own=a->country==country,front=Front(a);
            int active=0;for(int i=0;i<a->armyCount;++i){auto u=a->GetArmy(i);if(u&&u->country==country&&(ahead||u->active))++active;}
            if(!front&&!active&&a->info.areaType==0&&a->info.constructionType==0)continue;
            const int score=(active?1200:0)+(front?600:0)+std::min(500,StrategicValue(a))+std::min(200,a->armyCount*20);
            ranked.push_back({score,id});auto &best=regional[id/1024*2+(own?0:1)];if(score>best.first)best={score,id};
        }
        std::sort(ranked.begin(),ranked.end(),[](const std::pair<int,int> &a,const std::pair<int,int> &b){return a.first!=b.first?a.first>b.first:a.second<b.second;});
        std::vector<int> selected;std::set<int> seen;
        for(const auto &item:regional)if(selected.size()<48&&seen.insert(item.second.second).second)selected.push_back(item.second.second);
        for(const auto &item:ranked)if(selected.size()<48&&seen.insert(item.second).second)selected.push_back(item.second);
        std::ostringstream out;out<<"{\"sampled\":true,\"rows\":[";bool comma=false;std::vector<int> included;
        for(int id:selected){const size_t defs=definitions.size();const auto row=Row(Area(id));
            if(static_cast<size_t>(out.tellp())+row.size()>64*1024){definitions.resize(defs);continue;}
            if(comma)out<<',';comma=true;out<<row;included.push_back(id);
        }observed=included;
        out<<"],\"legalDeferred\":"<<(ahead?"true":"false")<<",\"legal\":[";comma=false;int units=0,options=0;
        if(ahead){out<<"]}";return out.str();}
        for(int id:included){auto a=Area(id);if(a->country!=country)continue;
"#####],
        after: r#####"            const bool own=a->country==country,front=Front(a);
            int active=0;for(int i=0;i<a->armyCount;++i){auto u=a->GetArmy(i);if(u&&u->country==country&&(ahead||u->active))++active;}
            if(!front&&!active&&a->info.areaType==0&&a->info.constructionType==0)continue;
            bool exposed=false;if(own)for(int i=0;i<a->armyCount;++i){auto u=a->GetArmy(i);if(AIStrategy::IsRemote(u)&&safety.Damage(a,u)>0)exposed=true;}
            const int score=(exposed?3000:0)+(active?1200:0)+(front?600:0)+std::min(500,StrategicValue(a))+std::min(200,a->armyCount*20);
            ranked.push_back({score,id});auto &best=regional[id/1024*2+(own?0:1)];if(score>best.first)best={score,id};
        }
        std::sort(ranked.begin(),ranked.end(),[](const std::pair<int,int> &a,const std::pair<int,int> &b){return a.first!=b.first?a.first>b.first:a.second<b.second;});
        std::vector<int> selected;std::set<int> seen;
        for(const auto &item:ranked)if(item.first>=3000&&selected.size()<48&&seen.insert(item.second).second)selected.push_back(item.second);
        for(const auto &item:regional)if(selected.size()<48&&seen.insert(item.second.second).second)selected.push_back(item.second.second);
        for(const auto &item:ranked)if(selected.size()<48&&seen.insert(item.second).second)selected.push_back(item.second);
        std::ostringstream out;out<<"{\"sampled\":true,\"rows\":[";bool comma=false;std::vector<int> included;
        for(int id:selected){const size_t defs=definitions.size();const auto row=Row(Area(id));
            if(static_cast<size_t>(out.tellp())+row.size()>64*1024){definitions.resize(defs);continue;}
            if(comma)out<<',';comma=true;out<<row;included.push_back(id);
        }observed.insert(observed.end(),included.begin(),included.end());
        out<<"],\"legalDeferred\":"<<(ahead?"true":"false")<<",\"legal\":[";comma=false;int units=0,options=0;
        if(ahead){out<<"]}";return out.str();}
        for(int id:included){auto a=Area(id);if(a->country!=country)continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"                    if(comma)out<<',';comma=true;
                    out<<"{\"from\":"<<id<<",\"target\":"<<to<<",\"unit\":"<<J(LlmUnitId(u))<<",\"attack\":"<<attack<<",\"moveCost\":"<<(move?g_Scene.GetMoveDistance(id,to,i):-1);
                    if(attack&&target->GetArmy(0))out<<",\"guaranteedKill\":"<<AIStrategy::CanGuaranteeKill(u,a,target->GetArmy(0),target);
                    out<<'}';++options;if(++offered==12||options>=128)break;
                }if(options>=128)break;
            }if(options>=128)break;
"#####],
        after: r#####"                    if(comma)out<<',';comma=true;
                    out<<"{\"from\":"<<id<<",\"target\":"<<to<<",\"unit\":"<<J(LlmUnitId(u))<<",\"attack\":"<<attack<<",\"moveCost\":"<<(move?g_Scene.GetMoveDistance(id,to,i):-1);
                    if(attack&&target->GetArmy(0))out<<",\"guaranteedKill\":"<<AIStrategy::CanGuaranteeKill(u,a,target->GetArmy(0),target);
                    if(move)out<<MoveSafety(target,u);
                    if(attack)out<<",\"frontAfterAttack\":"<<J(LlmUnitId(u));
                    out<<'}';++options;if(++offered==12||options>=128)break;
                }if(options>=128)break;
            }if(options>=128)break;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"    action.armyIndex=index;
    if(order.type=="move"&&target&&g_Scene.CheckMoveable(order.from,order.target,index))action.actionType=CountryAction::MOVE_ACTION;
    else if(order.type=="attack"&&target&&g_Scene.CheckAttackable(order.from,order.target,index))action.actionType=CountryAction::ATTACK_ACTION;
    else if(order.type=="front"&&index>0){action.actionType=CountryAction::MOVE_FRONT_ACTION;action.targetAreaId=source->id;}
    else if(order.type=="hold"&&army->active){action.actionType=CountryAction::INACTIVATE_ACTION;action.targetAreaId=source->id;}
    else return reject("行动目前不合法：检查行动力、范围、外交、路径、叠兵与部队状态。");
    return true;
"#####],
        after: r#####"    action.armyIndex=index;
    if(order.type=="move"&&target&&g_Scene.CheckMoveable(order.from,order.target,index))action.actionType=CountryAction::MOVE_ACTION;
    else if(order.type=="attack"&&target&&g_Scene.CheckAttackable(order.from,order.target,index))action.actionType=CountryAction::ATTACK_ACTION;
    else if(order.type=="front"){action.actionType=CountryAction::MOVE_FRONT_ACTION;action.targetAreaId=source->id;}
    else if(order.type=="hold"&&army->active){action.actionType=CountryAction::INACTIVATE_ACTION;action.targetAreaId=source->id;}
    else return reject("行动目前不合法：检查行动力、范围、外交、路径、叠兵与部队状态。");
    return true;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"    }
    out<<",\"restRule\":\"单位表最后一列为在当前地块本回合休整的补员量；guaranteedKill来自实际战斗规则的保守估计，仍应查看攻击后战报。\"";
    out<<",\"traitRules\":"<<J("sailor陆军无需运输船入水，按正常移动费用扣点；sailorWaterAttackBonus是对水中陆军的额外伤害百分比。mobileRetreat受伤存活后自动撤到相邻合法己方地块，优先敌军较少方向，无路可退则不移动。crossCountry每条连接只耗1点行动力，仍遵守单向、阻断及容量限制。");
    out<<",\"battlefield\":"<<view.Battlefield();
    int unitCount=0,activeCount=0;
    for(int id:country->areaIdList){auto a=Area(id);if(!a||!a->info.enable)continue;
"#####],
        after: r#####"    }
    out<<",\"restRule\":\"单位表最后一列为在当前地块本回合休整的补员量；guaranteedKill来自实际战斗规则的保守估计，仍应查看攻击后战报。\"";
    out<<",\"traitRules\":"<<J("sailor陆军无需运输船入水，按正常移动费用扣点；sailorWaterAttackBonus是对水中陆军的额外伤害百分比。mobileRetreat受伤存活后自动撤到相邻合法己方地块，优先敌军较少方向，无路可退则不移动。crossCountry每条连接只耗1点行动力，仍遵守单向、阻断及容量限制。");
    out<<",\"contactSafetyRules\":"<<J("contactSafety按当前叠兵顺序评估可见邻接攻击敌军恢复行动力、沿已知合法路线移动后集中连续攻击的潜在伤害，contactDamage是目标远程部队可能损失的HP，非必然战果。threats列出来源、部队、兵种、接近位置及抵达后剩余行动力。同一敌军在不同落点的风险不能相加当成多支敌军。移动到友军地块仍先在前排；screenFront是需要你另发front指令才会生效的护卫，screenedDamage为换阵后的风险。screenEffects为护卫移动到前排后[被保护uid,原风险,新风险]。零值仅指当前可见近身威胁，不保证不存在远程/空袭、未知敌军、后续增援或护卫离开后的危险。新字段缺失时根据原兵种、叠兵、地形和合法动作自行判断，不假定安全。");
    out<<",\"battlefield\":"<<view.Battlefield();
    int unitCount=0,activeCount=0;
    for(int id:country->areaIdList){auto a=Area(id);if(!a||!a->info.enable)continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r#####"        WriteNativeLog("Llm","plan received country=%s round=%d orders=%d objectives=%d elapsedMs=%lld",country->id,round,static_cast<int>(turn.orders.size()),static_cast<int>(turn.objectives.size()),static_cast<long long>(std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now()-turn.started).count()));
        if(turn.orders.empty()){RecordBatchFailure();turn.feedback+="\n没有收到可执行行动或查询。请逐支下令，或明确用end让剩余部队待命并结束回合。";}
    }
    while(!turn.orders.empty()){
        LlmOrder order=turn.orders.front();turn.orders.pop_front();
        if(order.type=="end"){
"#####],
        after: r#####"        WriteNativeLog("Llm","plan received country=%s round=%d orders=%d objectives=%d elapsedMs=%lld",country->id,round,static_cast<int>(turn.orders.size()),static_cast<int>(turn.objectives.size()),static_cast<long long>(std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now()-turn.started).count()));
        if(turn.orders.empty()){RecordBatchFailure();turn.feedback+="\n没有收到可执行行动或查询。请逐支下令，或明确用end让剩余部队待命并结束回合。";}
    }
    int satisfiedFormations=0;
    while(!turn.orders.empty()){
        LlmOrder order=turn.orders.front();turn.orders.pop_front();
        if(order.type=="end"){
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r#####"        }
        std::string reason;
        if(ValidateLlmOrder(country,order,action,reason)){
            turn.lastOrder=order;turn.action=action;turn.dispatched=true;turn.query=LlmOrder{};turn.requestedQueries.clear();return LlmTurnResult::Action;
        }
        WriteNativeLog("Llm","replan invalid order country=%s round=%d type=%s unit=%s from=%d target=%d card=%d reason=%s",country->id,round,order.type.c_str(),order.unit.c_str(),order.from,order.target,order.card,reason.c_str());
"#####],
        after: r#####"        }
        std::string reason;
        if(ValidateLlmOrder(country,order,action,reason)){
            if(order.type=="front"&&action.armyIndex==0){
                std::ostringstream satisfied;satisfied<<"\nfront unit="<<order.unit<<" from="<<order.from<<" result=already_front; requested formation already satisfied.\n";
                turn.feedback+=satisfied.str();
                WriteNativeLog("Llm","model formation already satisfied country=%s unit=%s from=%d",country->id,order.unit.c_str(),order.from);
                ++satisfiedFormations;continue;
            }
            turn.lastOrder=order;turn.action=action;turn.dispatched=true;turn.query=LlmOrder{};turn.requestedQueries.clear();return LlmTurnResult::Action;
        }
        WriteNativeLog("Llm","replan invalid order country=%s round=%d type=%s unit=%s from=%d target=%d card=%d reason=%s",country->id,round,order.type.c_str(),order.unit.c_str(),order.from,order.target,order.card,reason.c_str());
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r#####"        if(turn.orders.empty())break;
    }
    if(turn.failures>=3){PauseTurn("orders_without_progress",false);return LlmTurnResult::Waiting;}
    if(!turn.waiting)BeginPlan(country);
    return LlmTurnResult::Waiting;
}
"#####],
        after: r#####"        if(turn.orders.empty())break;
    }
    if(turn.failures>=3){PauseTurn("orders_without_progress",false);return LlmTurnResult::Waiting;}
    if(satisfiedFormations>0&&turn.requestedQueries.empty())RecordBatchFailure();
    if(!turn.waiting)BeginPlan(country);
    return LlmTurnResult::Waiting;
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r#####"            "每轮为关键地块列出敌军最早到达回合、可投入兵力、现有守军、能及时抵达的增援和缺口；两回合以后才到的部队不能冒充当前守军。同一支部队只承担当前能兼容的任务。攻下高收入、工业、资源或胜利目标后立即安排接防；出兵之前确认守军替换已到位，或消灭来敌后确实解除威胁。" +
            "指挥官与高级单位是机动主力，不能因为珍贵就长期留在大后方、满血待命或守低威胁地点。比较其突破、集火、救援、反击与驻防贡献；普通部队足以守住时轮换主力，只有主力能挽救关键点时果断救援。依据实际攻击加成、射程、剩余战力和恢复收益决定整补，禁止为补少量血量放弃决定性机会，也不作必败冲锋。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "regions覆盖全图，battlefield为重点战场，legal样例不是全部合法行动。ownForces是本国各驻军位置和部队表，complete=true表示已列全本国部队，此时不要为找部队重复翻阅owned。ownUnitCount和activeUnitCount为部队总数和激活数；ownForces不完整时才通过owned/units继续分页。没有驻军的领土详情按实际决策需要查询，不逐页重复扫描已知信息。previousQueries保留同一未改变战况下的已查询结果，各项使用其自己的definitions解释兵种索引；与queryResult、queryResults合并阅读，只有缺失或标记deferred的信息才再查询。queryContextTruncated时可按需重查较早页，不假定省略的数据不存在。" +
            "每次部署先预判可见敌军下个回合恢复行动力后的可达位置和移动后攻击范围：按有向links逐边累加entry费用，应用crossCountry、海陆运输、射程与外交限制，不能只看相邻地块。区分可能到达与最可能进攻，优先分析首都、城市、工业、资源产地和通往这些地点的防线缺口；同一敌军不能同时计作向多个方向投入的完整兵力。hidden区域保持未知，不虚构敌人或断言安全。" +
            "同时比较必要防守、主动扩张和集中突破的净收益，不等所有方向驻满兵才进攻。按敌军可能实际投入的兵力和重要据点失守代价保留必要守军，其余部队主动争夺空地、收入、工业、资源与生产设施。检查调走部队或攻击后占领是否暴露原驻地和后方，并把牵制、消灭敌军后降低的威胁计入判断。" +
"#####],
        after: r#####"            "每轮为关键地块列出敌军最早到达回合、可投入兵力、现有守军、能及时抵达的增援和缺口；两回合以后才到的部队不能冒充当前守军。同一支部队只承担当前能兼容的任务。攻下高收入、工业、资源或胜利目标后立即安排接防；出兵之前确认守军替换已到位，或消灭来敌后确实解除威胁。" +
            "指挥官与高级单位是机动主力，不能因为珍贵就长期留在大后方、满血待命或守低威胁地点。比较其突破、集火、救援、反击与驻防贡献；普通部队足以守住时轮换主力，只有主力能挽救关键点时果断救援。依据实际攻击加成、射程、剩余战力和恢复收益决定整补，禁止为补少量血量放弃决定性机会，也不作必败冲锋。" +
            "行动需结合地块税收、工业、资源、生产设施、地形、叠兵、通行方向和费用，敌军兵种、血量、反击、射程与克制；先集火高威胁单位，再机动占领，保留防线和经济。" +
            "火箭炮等远程火力的生存必须单独评估，不能把高攻击力当成抗近战能力。逐支检查contactSafety、敌军恢复行动力后的接近路线、反击能力和实际前排；附近有友军不等于有掩护。比较先撤到低风险且仍能开火的位置、调可及时抵达的坚实护卫并front置前、集火确定消灭贴近敌军三种方案，落实具体军令和先后依赖。原地开火不能耗尽逃生行动力后把脆弱火力留给敌人；没有完全安全落点时也应比较能显著降低损失的落点。无路可退时优先护卫、换阵、集中清除近身威胁或有效补给，不能只在文字中说保护。已受可靠保护或能确定解除全部威胁时保持输出，不见敌就机械后退。护卫先到位再释放火力，撤走前排前重新核对剩余保护；移动到友军叠兵后按screenFront明确下front，不能假定自动换阵。contactDamage只覆盖可见近身威胁，仍核对炮击、空袭及未知方向。所有保护、撤退、攻击、换阵仍必须由你明确下令，本地不会代办。" +
            "regions覆盖全图，battlefield为重点战场，legal样例不是全部合法行动。ownForces是本国各驻军位置和部队表，complete=true表示已列全本国部队，此时不要为找部队重复翻阅owned。ownUnitCount和activeUnitCount为部队总数和激活数；ownForces不完整时才通过owned/units继续分页。没有驻军的领土详情按实际决策需要查询，不逐页重复扫描已知信息。previousQueries保留同一未改变战况下的已查询结果，各项使用其自己的definitions解释兵种索引；与queryResult、queryResults合并阅读，只有缺失或标记deferred的信息才再查询。queryContextTruncated时可按需重查较早页，不假定省略的数据不存在。" +
            "每次部署先预判可见敌军下个回合恢复行动力后的可达位置和移动后攻击范围：按有向links逐边累加entry费用，应用crossCountry、海陆运输、射程与外交限制，不能只看相邻地块。区分可能到达与最可能进攻，优先分析首都、城市、工业、资源产地和通往这些地点的防线缺口；同一敌军不能同时计作向多个方向投入的完整兵力。hidden区域保持未知，不虚构敌人或断言安全。" +
            "同时比较必要防守、主动扩张和集中突破的净收益，不等所有方向驻满兵才进攻。按敌军可能实际投入的兵力和重要据点失守代价保留必要守军，其余部队主动争夺空地、收入、工业、资源与生产设施。检查调走部队或攻击后占领是否暴露原驻地和后方，并把牵制、消灭敌军后降低的威胁计入判断。" +
"#####,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r#####"            "对同一目标可明确追加repeat:1至8、whileLegal:true，表示仅由这支指定部队向该指定目标最多攻击该次数，每次按最新规则校验，条件不满足立即停止该重复项并记录反馈，其余你已下达的军令继续校验。本地不会更换部队、地点或补发任何行动。按实际行动力选择次数，适合明确需要连续集火的目标，可减少每次攻击后重新问询；需要依据新战果选择其它目标或改变战略时仍应等待下一批。不填这两个字段时只执行一次。展开后整批仍最多128次行动。" +
            "{\"type\":\"card\",\"card\":卡号,\"target\":地块号,\"unit\":仅单位卡需要的uid}；{\"type\":\"end\"}。" +
            "move走实际图连接和方向费用，不按画面距离，不占领跳过的地区；attack不必相邻，按兵种合法目标执行。front换前排，hold让部队本回合休整。" +
            "每批actions最多128条，尽量一次安排全军的确定行动，不把每批上限当成全回合上限。每个不依赖之前行动成功的move/attack/card/front/hold由你明确标记independent:true；有依赖的连续动作省略此标记。某条失败时只跳过之后的依赖动作，直到下一条你标记的独立动作，仍逐条按最新状态校验；被跳过动作在feedback标记skipped_dependency。不能把依赖前序击杀、占领或收入的动作标为独立。结束end不能独立，前序失败时须重新审阅并下令。未指定的部队不会自行行动。需看战果再决定的行动留到下一批；不能假定攻击必杀或沿用旧部队位置。招募、建设、补给、空袭、科研均通过card。" +
            "研究等无地块目标卡target=-1；单位卡必须指定目标单位uid；价格、解锁、冷却、使用次数、地形和自定义资源均须满足。" +
            "cards.available只表示当前可购买。每个可见地块的legalCards已列出此处可用的非单位卡；units.legalCards按uid列出单位卡；legalNoTargetCards列出target=-1的无目标卡。这些已提供的信息可直接用于下令，不要为同一信息额外查询。须累计预算，前序消费、招募和建设会改变实际可用性。只有缺少目标信息才用末尾查询{\"type\":\"cards\",\"target\":地块号,\"unit\":单位卡目标uid}；旧战报缺少legalCards时保留此查询方式。卡牌被拒绝后系统自动返回当前合法卡牌；为空时选择其它目标或行动，不重复失败指令。查询期间feedback保留最近执行及拒绝记录，不表示这些行动又执行了一次。" +
"#####],
        after: r#####"            "对同一目标可明确追加repeat:1至8、whileLegal:true，表示仅由这支指定部队向该指定目标最多攻击该次数，每次按最新规则校验，条件不满足立即停止该重复项并记录反馈，其余你已下达的军令继续校验。本地不会更换部队、地点或补发任何行动。按实际行动力选择次数，适合明确需要连续集火的目标，可减少每次攻击后重新问询；需要依据新战果选择其它目标或改变战略时仍应等待下一批。不填这两个字段时只执行一次。展开后整批仍最多128次行动。" +
            "{\"type\":\"card\",\"card\":卡号,\"target\":地块号,\"unit\":仅单位卡需要的uid}；{\"type\":\"end\"}。" +
            "move走实际图连接和方向费用，不按画面距离，不占领跳过的地区；attack不必相邻，按兵种合法目标执行。front换前排，hold让部队本回合休整。" +
            "units.frontUnit是当前真正的前排uid，rows按前排到后排排序；screenFront只是候选护卫，不表示已经换阵。attack会先把攻击者移到前排并留在那里（frontAfterAttack），因此火箭炮从后排开火后会失去前排掩护。受近身威胁时，必须在最后一次火箭炮攻击之后明确给仍在同地块的护卫发front，再决定end；先front护卫再开火不能保持保护。护卫可在行动力用尽后换到前排，front不消耗行动力。不能把上批拟下达的命令当作执行成功，实际位置和前排始终以最新战报与feedback为准。" +
            "每批actions最多128条，尽量一次安排全军的确定行动，不把每批上限当成全回合上限。每个不依赖之前行动成功的move/attack/card/front/hold由你明确标记independent:true；有依赖的连续动作省略此标记。某条失败时只跳过之后的依赖动作，直到下一条你标记的独立动作，仍逐条按最新状态校验；被跳过动作在feedback标记skipped_dependency。不能把依赖前序击杀、占领或收入的动作标为独立。结束end不能独立，前序失败时须重新审阅并下令。未指定的部队不会自行行动。需看战果再决定的行动留到下一批；不能假定攻击必杀或沿用旧部队位置。招募、建设、补给、空袭、科研均通过card。" +
            "研究等无地块目标卡target=-1；单位卡必须指定目标单位uid；价格、解锁、冷却、使用次数、地形和自定义资源均须满足。" +
            "cards.available只表示当前可购买。每个可见地块的legalCards已列出此处可用的非单位卡；units.legalCards按uid列出单位卡；legalNoTargetCards列出target=-1的无目标卡。这些已提供的信息可直接用于下令，不要为同一信息额外查询。须累计预算，前序消费、招募和建设会改变实际可用性。只有缺少目标信息才用末尾查询{\"type\":\"cards\",\"target\":地块号,\"unit\":单位卡目标uid}；旧战报缺少legalCards时保留此查询方式。卡牌被拒绝后系统自动返回当前合法卡牌；为空时选择其它目标或行动，不重复失败指令。查询期间feedback保留最近执行及拒绝记录，不表示这些行动又执行了一次。" +
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.h",
        before: &[],
        after: r#####"#pragma once

#include <map>
#include <vector>

struct CArea;
struct CArmy;
struct CCountry;

namespace AIStrategy {
// A read-only, one-decision snapshot. It never creates orders or campaign plans.
class RangedSafety {
public:
    struct Contact { CArea *source; CArea *position; CArmy *army; int movement; };
    void Reset(CCountry *country, const std::vector<unsigned char> &visible = {});
    const std::vector<Contact> &Contacts(int area, CArmy *departing = nullptr);
    int Damage(CArea *position, CArmy *remote, CArmy *front = nullptr,
               CArmy *departing = nullptr, CArmy *eliminated = nullptr);
    int Risk(CArea *position, CArmy *remote, CArmy *front = nullptr,
             CArmy *departing = nullptr, CArmy *eliminated = nullptr);
    int MoveValue(CArea *source, CArea *target, CArmy *army);
    int DepartureValue(CArea *source, CArmy *army);
private:
    void Build(CArea *vacated, std::map<int, std::vector<Contact>> &result);
    CCountry *country = nullptr;
    bool built = false;
    std::vector<unsigned char> visible;
    std::map<int, std::vector<Contact>> contacts;
    std::map<CArmy *, CArea *> positions;
    std::map<int, std::map<int, std::vector<Contact>>> vacatedContacts;
    std::map<std::pair<CArea *, CArmy *>, int> damageCache;
};
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp",
        before: &[],
        after: r#####"#include "easytech.h"
#include "AIRangedSafety.h"
#include "AIStrategy.h"
#include "AIPlans.h"
#include "../AreaMovementCost.h"
#include "../DiplomacySystem.h"
#include "../ConquestScenarioEvents.h"
#include <algorithm>
#include <queue>

namespace AIStrategy {
void RangedSafety::Reset(CCountry *owner, const std::vector<unsigned char> &visibility) {
    country = owner; visible = visibility; built = false;
    contacts.clear(); damageCache.clear(); positions.clear(); vacatedContacts.clear();
    if (country) for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (area && area->country == country) for (int i = 0; i < area->armyCount; ++i)
            positions[area->GetArmy(i)] = area;
    }
}

void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
    if (!country) return;
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    std::vector<int> remaining(count, -1), touched;
    for (int id = 0; id < count; ++id) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) continue;
            if (vacated) {
                const auto affected = contacts.find(vacated->id);
                if (affected == contacts.end() || std::none_of(affected->second.begin(), affected->second.end(),
                    [&](const Contact &entry) { return entry.army == army; })) continue;
            }
            const auto ability = army->basicAbilities;
            // Contact fire only; long-range, air and splash risks remain separate tactical inputs.
            if (ability->targetingMode != ARMY_TARGET_ADJACENT || army->IsAirForce() ||
                IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
            if (budget <= 0) continue;
            for (int previous : touched) remaining[previous] = -1;
            touched.clear(); touched.push_back(id); remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
                    if (entry == best.end() || entry->second.movement < left ||
                        (entry->second.movement == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(entry->second.position)))
                        best[next] = {source, position, army, left};
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = CanPlanMoveTo(current, next, index, id);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = owner && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)) &&
                            (target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() || army->HasCard(CARRIER) : !army->IsNavy());
                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || remaining[next] >= available) continue;
                    if (remaining[next] < 0) touched.push_back(next);
                    remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
                if (vacated && result.find(entry.first) == result.end()) {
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

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    const auto source = positions.find(departing);
    if (source != positions.end() && source->second->id != area && source->second->armyCount == 1 &&
        !source->second->armyDrafting && !source->second->armyMovingIn && !source->second->armyMovingToFront) {
        CArea *vacated = source->second;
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

int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated) {
    if (!position || !remote || remote->hp <= 0 || !IsRemote(remote)) return 0;
    const bool cacheable = !front && !departing && !eliminated;
    const auto key = std::make_pair(position, remote);
    const auto cached = damageCache.find(key);
    if (cacheable && cached != damageCache.end()) return cached->second;
    std::vector<CArmy *> stack;
    if (front && front != departing) stack.push_back(front);
    // A moved unit arrives at the front; merely joining a friendly stack is not protection.
    if (position->GetArmyIdx(remote) < 0 && remote != front) stack.push_back(remote);
    for (int i = 0; i < position->armyCount; ++i) {
        CArmy *unit = position->GetArmy(i);
        if (unit && unit->hp > 0 && unit != front && unit != departing) stack.push_back(unit);
        if (unit == remote) break;
    }
    auto victim = std::find(stack.begin(), stack.end(), remote);
    if (victim == stack.end()) return 0;
    stack.erase(victim + 1, stack.end());
    std::vector<int> hp;
    for (auto unit : stack) hp.push_back(unit->hp);
    CArmy *moving = position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    auto threats = Contacts(position->id, moving);
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return ForecastCombat(a.source, a.position, a.army, position, remote, a.army->hp, remote->hp).damage >
               ForecastCombat(b.source, b.position, b.army, position, remote, b.army->hp, remote->hp).damage;
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
        if (enemy.army == eliminated) continue;
        int enemyHp = enemy.army->hp, movement = enemy.movement;
        while (movement > 0 && enemyHp > 0 && hp.back() > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = ForecastCombat(enemy.source, enemy.position, enemy.army, position,
                                                stack[first], enemyHp, hp[first]);
            const bool killed = forecast.damage >= hp[first];
            hp[first] -= forecast.damage; enemyHp -= forecast.counter;
            const auto ability = enemy.army->basicAbilities;
            if (ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i)
                hp[i] -= static_cast<int>(forecast.damage * std::max(0.0f, 1.0f - (i - first) / ability->stackSplashFalloff));
            const bool freeKill = killed && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if (!freeKill) movement -= std::max(1, ability->attackCost);
        }
        if (hp.back() <= 0) break;
    }
    const int damage = std::min(remote->hp, std::max(0, remote->hp - hp.back()));
    if (cacheable) damageCache[key] = damage;
    return damage;
}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated) {
    const int damage = Damage(position, remote, front, departing, eliminated);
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

int RangedSafety::MoveValue(CArea *source, CArea *target, CArmy *army) {
    int value = 0;
    if (IsRemote(army)) value += Risk(source, army) - Risk(target, army);
    if (target->country == country && !IsRemote(army) && !army->IsTransport()) {
        for (int i = 0; i < target->armyCount; ++i) {
            CArmy *remote = target->GetArmy(i);
            if (IsRemote(remote)) value += Risk(target, remote) - Risk(target, remote, army);
        }
    }
    return std::max(-1000000, std::min(1000000, value * 6));
}
}
"#####,
    },
];
