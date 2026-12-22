use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/CMakeLists.txt",
        before: &[r######"        code/LlmObservation.cpp
"######],
        after: r######"        code/LlmObservation.cpp
        code/LlmTactics.cpp
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.h",
        before: &[r######"void ResetVictoryPriorities();
"######],
        after: r######"void ResetVictoryPriorities();
bool IsDefeatRelevantArea(CCountry *country, CArea *area);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIGoals.cpp",
        before: &[r######"void ResetVictoryPriorities() {"######],
        after: r######"bool IsDefeatRelevantArea(CCountry *country, CArea *area) { return country && area && Core(country, area); }
void ResetVictoryPriorities() {"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"#include "ai/AIRangedSafety.h"
"######],
        after: r######"#include "ai/AIRangedSafety.h"
#include "ai/AIGoals.h"
#include "LlmTactics.h"
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"    bool ahead;std::vector<int> observed;AIStrategy::RangedSafety safety;
    explicit View(CCountry *c,bool planningAhead=false):country(c),visible(Visibility(c)),ahead(planningAhead){safety.Reset(c,visible);}
"######],
        after: r######"    bool ahead;std::vector<int> observed;AIStrategy::RangedSafety safety;LlmTactics tactics;
    std::map<CCountry*,int> coreCounts,armyCounts;
    bool allKnown=true;
    explicit View(CCountry *c,bool planningAhead=false):country(c),visible(Visibility(c)),ahead(planningAhead),tactics(c,visible){
        safety.Reset(c,visible);
        for(int id=0;id<g_Scene.areaCount;++id){auto a=Area(id);if(!a)continue;
            if(!visible[id]&&a->country!=country){allKnown=false;continue;}
            if(a->country){coreCounts[a->country]+=AIStrategy::IsDefeatRelevantArea(a->country,a);armyCounts[a->country]+=a->armyCount;}
        }
    }
    bool LossEliminatesOwner(CArea *a){
        if(!a->country||(!allKnown&&a->country!=country))return false;
        return a->country->defeatType==ARMY?a->armyCount>0&&armyCounts[a->country]==a->armyCount
            :AIStrategy::IsDefeatRelevantArea(a->country,a)&&coreCounts[a->country]==1;
    }
    std::string Defense(const LlmTactics::Defense &d){
        std::ostringstream o;o<<"{\"units\":"<<d.units<<",\"hp\":"<<d.hp<<",\"expectedLoss\":"<<d.expectedLoss
            <<",\"expectedKilled\":"<<d.expectedKilled<<",\"attackers\":"<<d.attackers<<",\"capturers\":"<<d.capturers
            <<",\"expectedClear\":"<<d.expectedClear<<",\"captureRisk\":"<<d.captureRisk<<",\"specialEffects\":"<<d.uncertain<<'}';
        return o.str();
    }
    std::string TacticalArea(CArea *a,int after=-1,bool detail=false){
        std::ostringstream o;o<<"{\"id\":"<<a->id<<",\"kind\":"<<a->info.areaType<<",\"income\":["<<a->GetRealTax()<<','<<a->GetIndustry()
            <<"],\"city\":"<<a->GetCityLevel()<<",\"industry\":"<<a->GetIndustryLevel()
            <<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(a)<<",\"defense\":"<<Defense(tactics.Assess(a));
        if(detail){
            const auto &threats=tactics.Threats(a->id);const int end=std::min(static_cast<int>(threats.size()),after+1+16);
            o<<",\"threats\":[";
            for(int i=after+1;i<end;++i){const auto &t=threats[i];if(i>after+1)o<<',';
                observed.push_back(t.source->id);observed.push_back(t.position->id);
                o<<"{\"unit\":"<<J(LlmUnitId(t.army))<<",\"country\":"<<J(t.army->country->id)<<",\"from\":"<<t.source->id
                    <<",\"approach\":"<<t.position->id<<",\"movement\":"<<t.movement<<",\"hp\":"<<t.army->hp
                    <<",\"def\":"<<Definition(t.army->basicAbilities)<<",\"attack\":"<<t.attack
                    <<",\"enterEmpty\":"<<t.enterEmpty<<",\"occupyAfterAttack\":"<<t.occupyAfterAttack<<'}';
            }
            o<<"],\"totalThreats\":"<<threats.size()<<",\"nextAfter\":"<<(end<static_cast<int>(threats.size())?end-1:-1);
        }
        o<<'}';return o.str();
    }
    std::string TacticalSites(int after=-1){
        std::vector<std::pair<long long,int>> ranked;
        for(int id:country->areaIdList){auto a=Area(id);if(!a||!a->info.enable||a->country!=country)continue;
            const auto d=tactics.Assess(a);
            long long value=std::max(0,StrategicValue(a));
            for(const auto &r:Gameplay::config.resources)if(Gameplay::ResourceEnabled(r.id))value+=std::max(0,GameplayAreaIncome(id,r.id))*30LL;
            const long long priority=(LossEliminatesOwner(a)?10000000LL:0)+(d.captureRisk?1000000LL:0)
                +(d.expectedClear?500000LL:0)+(d.attackers||d.capturers?100000LL:0)+value*10+d.expectedLoss;
            ranked.push_back({priority,id});
        }
        std::sort(ranked.begin(),ranked.end(),[](const std::pair<long long,int>&a,const std::pair<long long,int>&b){
            return a.first!=b.first?a.first>b.first:a.second<b.second;
        });
        const int end=std::min(static_cast<int>(ranked.size()),after+1+16);
        std::ostringstream o;o<<"{\"scope\":\"tactics\",\"total\":"<<ranked.size()<<",\"rows\":[";
        for(int i=after+1;i<end;++i){if(i>after+1)o<<',';o<<TacticalArea(Area(ranked[i].second));}
        o<<"],\"nextAfter\":"<<(end<static_cast<int>(ranked.size())?end-1:-1)<<'}';return o.str();
    }
    std::string Combat(CArea *source,CArea *target,CArmy *army){
        auto defender=target->GetArmy(0);if(!defender||army->IsTransport())return "";
        const auto forecast=AIStrategy::ForecastCombat(source,source,army,target,defender,army->hp,defender->hp);
        std::ostringstream o;o<<",\"combat\":{\"damage\":"<<forecast.damage<<",\"counter\":"<<forecast.counter
            <<",\"defender\":"<<J(LlmUnitId(defender))<<",\"defenderHp\":"<<defender->hp
            <<",\"stackCount\":"<<target->armyCount<<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(target)
            <<",\"sourceAfterCounter\":"<<Defense(tactics.Assess(source,nullptr,army,std::max(0,army->hp-forecast.counter)))<<'}';
        if(army->basicAbilities->canOccupy&&source->info.sea==target->info.sea)
            o<<",\"sourceIfOccupying\":"<<Defense(tactics.Assess(source,army));
        return o.str();
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"<<",\"unitCount\":"<<a->armyCount<<",\"units\":"<<Units(a)<<",\"resources\":[";"######],
        after: r######"<<",\"lossEliminatesOwner\":"<<LossEliminatesOwner(a)<<",\"unitCount\":"<<a->armyCount<<",\"units\":"<<Units(a)<<",\"resources\":[";"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"        if(query.type.empty()||query.type=="owned")return Owned(query.from);
"######],
        after: r######"        if(query.type.empty()||query.type=="owned")return Owned(query.from);
        if(query.type=="tactics"){
            if(query.target<0)return TacticalSites(query.from);
            auto target=Area(query.target);
            if(!target||!target->info.enable||!visible[target->id]||target->country!=country)
                return "{\"error\":\"防务查询需要当前本国地块\"}";
            return "{\"scope\":\"tactics\",\"area\":"+TacticalArea(target,query.from,true)+"}";
        }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"            int count=0,cursor=query.target;bool more=false;
            for(int id=query.target+1;id<g_Scene.areaCount;++id){"######],
        after: r######"            int count=0,cursor=query.target;bool more=false;
            std::map<int,int> moves;for(const auto &move:GetAreaReachableMoves(a->id,index))moves.emplace(move);
            for(int id=query.target+1;id<g_Scene.areaCount;++id){"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"                const bool attack=g_Scene.CheckAttackable(a->id,id,index),move=g_Scene.CheckMoveable(a->id,id,index);"######],
        after: r######"                const bool attack=g_Scene.CheckAttackable(a->id,id,index),move=moves.count(id)>0;"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"                out<<"{\"target\":"<<id<<",\"attack\":"<<(attack?"true":"false")<<",\"moveCost\":"<<(move?g_Scene.GetMoveDistance(a->id,id,index):-1);
                if(move)out<<MoveSafety(target,army);
                if(attack)out<<",\"frontAfterAttack\":"<<J(LlmUnitId(army));
"######],
        after: r######"                out<<"{\"target\":"<<id<<",\"attack\":"<<(attack?"true":"false")<<",\"moveCost\":"<<(move?moves.at(id):-1);
                if(move){
                    out<<MoveSafety(target,army)<<",\"sourceAfterDeparture\":"<<Defense(tactics.Assess(a,army));
                    if(target->country==country)out<<",\"arrivalDefense\":"<<Defense(tactics.Assess(target,nullptr,army));
                }
                if(attack)out<<",\"frontAfterAttack\":"<<J(LlmUnitId(army))<<Combat(a,target,army);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"                    if(move)out<<MoveSafety(target,u);
                    if(attack)out<<",\"frontAfterAttack\":"<<J(LlmUnitId(u));
"######],
        after: r######"                    if(move)out<<MoveSafety(target,u)<<",\"sourceAfterDeparture\":"<<Defense(tactics.Assess(a,u));
                    if(attack)out<<",\"frontAfterAttack\":"<<J(LlmUnitId(u))<<Combat(a,target,u);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"    out<<",\"battlefield\":"<<view.Battlefield();
"######],
        after: r######"    out<<",\"tacticalRules\":"<<J("以最快完成实际胜利为目标。tacticalSites覆盖本国地块并按紧急程度分页，不能用battlefield抽样代替防务检查；tactics不推进回合。defense按可见敌军下次恢复行动力后、已知路线和真实射程估计依次集火，包含远程攻击与空地占领；同一敌军可威胁多个地点但不是多支兵力。expectedLoss/expectedKilled/expectedClear是均值推演，不是最坏随机结果或必然战果；不含新购卡牌、未知敌军、突破后新增路线和己方回合末恢复，specialEffects标记撤退、邻区溅射或建筑破坏等会改变估计的机制。captureRisk为当前或假设阵列可能被清空并占领；零风险不保证安全。enterEmpty表示守军不存在时敌军可进入，不能直接当作已穿过当前守军。sourceAfterDeparture只移除所选单位；arrivalDefense假设其抵达友军地块前排；sourceAfterCounter只计本次预期反击并把攻击者置前，尚未扣除敌方受到的损失；sourceIfOccupying用于检查击杀后离开原驻地的缺口。combat给出单次平均伤害与反击，按叠兵、连续攻击和真实反馈集火，不把平均击杀当必杀。lossEliminatesOwner只在本国或全图已知且按真实败亡条件确认最后目标时为真；false不代表无价值或敌国必有其它核心。所有估计仅供你独立决策，不会自动留兵、招募或代替你行动。");
    out<<",\"tacticalSites\":"<<view.TacticalSites();
    out<<",\"battlefield\":"<<view.Battlefield();
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"        guard->areas=view.observed;
"######],
        after: r######"        guard->areas=view.observed;
        for(int id=0;id<g_Scene.areaCount;++id)if(view.visible[id])guard->areas.push_back(id);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r######"if(order.type=="owned"||order.type=="inspect"||order.type=="units"||order.type=="links"||order.type=="legal"||order.type=="cards"){"######],
        after: r######"if(order.type=="owned"||order.type=="inspect"||order.type=="units"||order.type=="links"||order.type=="legal"||order.type=="cards"||order.type=="tactics"){"######,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r######"                    if (!kind.matches("move|attack|card|front|hold|objective|end|owned|inspect|units|links|legal|cards")) throw new LlmConnection.Problem("未知行动。", true);"######],
        after: r######"                    if (!kind.matches("move|attack|card|front|hold|objective|end|owned|inspect|units|links|legal|cards|tactics")) throw new LlmConnection.Problem("未知行动。", true);"######,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r######"                    boolean query=kind.matches("owned|inspect|units|links|legal|cards");"######],
        after: r######"                    boolean query=kind.matches("owned|inspect|units|links|legal|cards|tactics");"######,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r######"                    from[i] = integer(action, kind.matches("owned|units|links") ? "after" : "from", -1, -1, 32766);"######],
        after: r######"                    from[i] = integer(action, kind.matches("owned|units|links|tactics") ? "after" : "from", -1, -1, 32766);"######,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r######"            "你是当前国家的最高统帅，唯一目标是按实际胜败条件赢下对局。每个国家独立思考，不能控制其它国家或假设获得它们的私密计划。" +"######],
        after: r######"            "你是当前国家的最高统帅，首要目标是在避免本国先败亡的约束下，以最少回合达成实际胜利。优先结束战争和消除敌军作战能力，不能用低价值扩张、无效换血、反复退守或积攒资源拖延胜利。每个国家独立思考，不能控制其它国家或假设获得它们的私密计划。" +"######,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r######"            "指挥官与高级单位是机动主力，不能因为珍贵就长期留在大后方、满血待命或守低威胁地点。比较其突破、集火、救援、反击与驻防贡献；普通部队足以守住时轮换主力，只有主力能挽救关键点时果断救援。依据实际攻击加成、射程、剩余战力和恢复收益决定整补，禁止为补少量血量放弃决定性机会，也不作必败冲锋。" +"######],
        after: r######"            "每批先检查tacticalSites与lossEliminatesOwner：本轮能完成决定性击杀或占领时，先比较最快的胜利军令；否则先解决敌军下一次行动就能夺取的最后核心、关键生产点和高收益空地。重要地块有守军也不等于守得住，按敌军完整行动力、移动后攻击、远程支援和多支连续集火复核defense，不能只看邻接或总血量。用tactics查询具体威胁来源，优先通过歼灭威胁同时取得进展；留守、及时增援、换阵或补给只保留必要规模，不能每条可能路线都重复预留整支同一敌军的防守兵力。" +
            "规划明确的主攻方向和最短终结路径，比较拿下敌方最后核心、消灭其最后部队、摧毁能持续出兵的枢纽与单纯占空地的回合收益。集火同一目标时先用低反击风险火力压血，再由能占领的部队收尾；使用combat的预期伤害与guaranteedKill区分均值和必杀，预留随机失败后的补刀或撤退余量。新招募单位本回合不能行动，不把未到达增援算成现有守军。不必追求全军零损失，有把握更早取胜或解除决定性威胁的合理交换应执行。" +
            "每次move检查sourceAfterDeparture，每次可能击杀占领的attack检查sourceIfOccupying；将出发地和新占领地一起分配守备，不能只顾目的地。sourceAfterCounter用于识别开火换前排和反击后原防线变脆；仍需扣除已真实歼灭的威胁再判断。遇到随机战果、撤退、占领或关键敌军死亡，先根据新战报重估相关军令，不能把预期清场写成已经清场。不要为了保护低价值地块取消本轮能结束战争的行动。" +
            "tacticalSites不是全图战场抽样：它按紧急程度覆盖本国地块；必要时用{\"type\":\"tactics\",\"after\":上页nextAfter}继续，首次after=-1；用{\"type\":\"tactics\",\"target\":本国地块,\"after\":-1}查看该地块威胁来源，按area.nextAfter继续威胁分页。这些是只读查询，仍遵守末尾最多8项规则。结束回合前核对关键据点剩余守军、远程最后前排、尚未执行的决定性进攻和行动依赖；说明放弃机会或暴露重要据点的具体取舍，而不是机械end。旧战报缺少这些可选字段时按原信息和原查询判断，不假定风险为零。" +
            "指挥官与高级单位是机动主力，不能因为珍贵就长期留在大后方、满血待命或守低威胁地点。比较其突破、集火、救援、反击与驻防贡献；普通部队足以守住时轮换主力，只有主力能挽救关键点时果断救援。依据实际攻击加成、射程、剩余战力和恢复收益决定整补，禁止为补少量血量放弃决定性机会，也不作必败冲锋。" +"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmTactics.h",
        before: &[],
        after: r######"#pragma once
#include <map>
#include <vector>

struct CArmy;
struct CArea;
struct CCountry;
class MapAreaSpatialIndex;

class LlmTactics {
public:
    struct Threat {
        CArea *source = nullptr;
        CArea *position = nullptr;
        CArmy *army = nullptr;
        int movement = 0;
        bool attack = false;
        bool enterEmpty = false;
        bool occupyAfterAttack = false;
    };
    struct Defense {
        int units = 0;
        int hp = 0;
        int expectedLoss = 0;
        int expectedKilled = 0;
        int attackers = 0;
        int capturers = 0;
        bool expectedClear = false;
        bool captureRisk = false;
        bool uncertain = false;
    };
    LlmTactics(CCountry *viewer, const std::vector<unsigned char> &visible);
    const std::vector<Threat> &Threats(int area);
    Defense Assess(CArea *area, CArmy *departing = nullptr, CArmy *front = nullptr,
                   int frontHp = -1);
    bool Known(int area) const;
private:
    struct Reach {
        CArea *source;
        CArmy *army;
        std::vector<std::pair<int, int>> positions;
    };
    void Build();
    void Index(const Reach &reach, const MapAreaSpatialIndex &spatial);
    bool EmptyEntry(CArmy *army, CArea *target) const;
    CCountry *viewer;
    const std::vector<unsigned char> &visible;
    bool built = false;
    std::map<int, std::vector<Threat>> threats;
    std::map<int, Defense> defenses;
};
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmTactics.cpp",
        before: &[],
        after: r######"#include "easytech.h"
#include "LlmTactics.h"
#include "ai/AIStrategy.h"
#include "ai/AIPlans.h"
#include "AreaMovementCost.h"
#include "DiplomacySystem.h"
#include "ConquestScenarioEvents.h"
#include "MapAreaSpatialIndex.h"
#include "easytech/WorldWrap.h"
#include <algorithm>
#include <queue>
#include <set>

LlmTactics::LlmTactics(CCountry *owner, const std::vector<unsigned char> &visibility)
    : viewer(owner), visible(visibility) {}

bool LlmTactics::Known(int id) const {
    return id >= 0 && id < static_cast<int>(visible.size()) && visible[id];
}

bool LlmTactics::EmptyEntry(CArmy *army, CArea *target) const {
    if (!target->info.enable || GetAreaUnitCapacity(target->id) <= 0 ||
        target->armyDrafting || target->armyMovingIn || target->armyMovingToFront) return false;
    if (!target->info.sea) return !army->IsNavy();
    return army->IsNavy() || army->HasCard(CARRIER) ||
        army->basicAbilities->CanSailWithoutTransport();
}

void LlmTactics::Build() {
    built = true;
    const int count = g_Scene.GetNumAreas();
    MapAreaSpatialIndex spatial;
    std::vector<MapAreaSpatialIndex::Entry> points;
    for (int id : viewer->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || !Known(id) || area->country != viewer) continue;
        const float x = WorldWrap::Coordinate(area->info.armyPos[0], g_Scene.camera.topLeftPos[0], g_Scene.camera.mapSize[0]);
        const float y = area->info.armyPos[1];
        points.push_back({{x,y,x,y},id});
    }
    spatial.BuildEntries(points);
    std::vector<int> remaining(count, -1), touched;
    for (int id = 0; id < count; ++id) {
        CArea *source = g_Scene.GetArea(id);
        if (!Known(id) || !source || !source->info.enable) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->country || !army->basicAbilities || army->hp <= 0 ||
                army->country == viewer ||
                !CanCountryInitiateAttack(army->country, viewer, IsDiplomacyAiControlled(army->country)) ||
                IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = AIStrategy::NextTurnMovement(army, source);
            if (budget <= 0) continue;
            for (int previous : touched) remaining[previous] = -1;
            touched.clear(); touched.push_back(id); remaining[id] = budget;
            Reach reach{source, army, {}};
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second;
                pending.pop();
                if (remaining[current] != left) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                reach.positions.push_back({current, left});
                if (left <= 0) continue;
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!Known(next) || !target || !target->info.enable) continue;
                    if (current != id && target->info.sea && !army->IsNavy() &&
                        !army->basicAbilities->CanSailWithoutTransport()) continue;
                    if (!AIStrategy::CanPlanMoveTo(current, next, index, id)) continue;
                    int available = left;
                    if (!source->info.sea && target->info.sea && !army->IsNavy() &&
                        !army->basicAbilities->CanSailWithoutTransport())
                        available = std::min(available, AIStrategy::NextTurnMovement(army, target));
                    const int nextLeft = available - GetArmyTransitionMovementCost(army, current, next);
                    if (nextLeft < 0 || remaining[next] >= nextLeft) continue;
                    if (remaining[next] < 0) touched.push_back(next);
                    remaining[next] = nextLeft;
                    const bool through = target->info.sea
                        ? army->IsNavy() || army->basicAbilities->CanSailWithoutTransport()
                        : target->country == source->country || target->armyCount == 0;
                    if (through) pending.push({nextLeft, next});
                    else reach.positions.push_back({next, nextLeft});
                }
            }
            Index(reach, spatial);
        }
    }
}

void LlmTactics::Index(const Reach &reach, const MapAreaSpatialIndex &spatial) {
    CArmy *army = reach.army;
    const auto ability = army->basicAbilities;
    const bool occupation = CanCountryOccupyTerritory(army->country, viewer, IsDiplomacyAiControlled(army->country));
    std::map<int, Threat> best;
    float radius = army->GetCombatRadius(army->country);
    if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = army->country->AirstrikeRadius();
    for (const auto &entry : reach.positions) {
        CArea *position = g_Scene.GetArea(entry.first);
        const int left = entry.second;
        std::vector<int> candidates{position->id}, rangedTargets;
        if (left > 0) {
            for (int n = 0; n < g_Scene.GetNumAdjacentAreas(position->id); ++n)
                candidates.push_back(g_Scene.GetAdjacentAreaID(position->id,n));
            if ((ability->UsesCombatRadius() || army->IsTransport()) && radius > 0) {
                const float width = g_Scene.camera.mapSize[0];
                const float x = WorldWrap::Coordinate(position->info.armyPos[0], g_Scene.camera.topLeftPos[0], width);
                const float y = position->info.armyPos[1];
                for (int copy = WorldWrap::IsValid(width) ? -1 : 0; copy <= (WorldWrap::IsValid(width) ? 1 : 0); ++copy) {
                    const float center = x + copy * width;
                    spatial.Query({center-radius,y-radius,center+radius,y+radius},candidates);
                }
            } else if (ability->targetingMode == ARMY_TARGET_RANGE) {
                rangedTargets = CActionAssist::Instance()->getSpecialRangeNeighbourIds(position->id,
                    std::max(1,ability->minRange),ability->maxRange);
                std::sort(rangedTargets.begin(),rangedTargets.end());
                candidates.insert(candidates.end(),rangedTargets.begin(),rangedTargets.end());
            }
        }
        std::sort(candidates.begin(),candidates.end());
        candidates.erase(std::unique(candidates.begin(),candidates.end()),candidates.end());
        for (int id : candidates) {
            CArea *target = Known(id) ? g_Scene.GetArea(id) : nullptr;
            if (!target || !target->info.enable || target->country != viewer) continue;
            auto &threat = best[id];
            threat.source = reach.source; threat.army = army;
            if (occupation && EmptyEntry(army,target)) {
                if (position == target) threat.enterEmpty = true;
                if (left > 0 && g_Scene.CheckAdjacent(position->id,id) &&
                    (!army->IsTransport() || !IsDiplomacyAiControlled(army->country)) &&
                    !(position != reach.source && target->info.sea && !army->IsNavy() &&
                      !ability->CanSailWithoutTransport())) {
                    int available = left;
                    if (!reach.source->info.sea && target->info.sea && !army->IsNavy() &&
                        !ability->CanSailWithoutTransport())
                        available = std::min(available,AIStrategy::NextTurnMovement(army,target));
                    if (available >= GetArmyTransitionMovementCost(army,position->id,id))
                        threat.enterEmpty = true;
                }
            }
            if (left <= 0 || position == target) continue;
            if (army->IsTransport()) {
                const float distance = g_Scene.GetTwoAreasDistance(position->id,id);
                if (occupation && position == reach.source && !target->info.sea &&
                    army->hp > army->GetMaxStrength()/2 && EmptyEntry(army,target) &&
                    radius > 0 && distance > 0 && distance < radius)
                    threat.enterEmpty = true;
                continue;
            }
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

const std::vector<LlmTactics::Threat> &LlmTactics::Threats(int id) {
    if (!built) Build();
    static const std::vector<Threat> empty;
    const auto found = threats.find(id);
    return found == threats.end() ? empty : found->second;
}

LlmTactics::Defense LlmTactics::Assess(CArea *area, CArmy *departing, CArmy *front, int frontHp) {
    const bool cacheable = !departing && !front;
    const auto cached = defenses.find(area->id);
    if (cacheable && cached != defenses.end()) return cached->second;
    Defense result;
    std::vector<CArmy *> stack;
    if (front && front != departing && front->hp > 0 && frontHp != 0) stack.push_back(front);
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (army && army != departing && army != front && army->hp > 0) stack.push_back(army);
    }
    std::vector<int> hp;
    for (auto army : stack) {
        const int strength = army == front && frontHp >= 0 ? std::min(frontHp, army->hp) : army->hp;
        hp.push_back(std::max(0, strength));
        result.hp += std::max(0, strength);
        result.uncertain |= army->basicAbilities->mobileRetreat;
        if (strength > 0) ++result.units;
    }
    auto incoming = Threats(area->id);
    for (const auto &enemy : incoming) {
        result.attackers += enemy.attack;
        result.capturers += enemy.enterEmpty || enemy.occupyAfterAttack;
        result.uncertain |= enemy.army->basicAbilities->mobileRetreat ||
            enemy.army->basicAbilities->adjacentSplashPercent > 0 ||
            enemy.army->basicAbilities->constructionDamageChance > 0;
    }
    int viewerIndex = 0;
    std::map<CCountry *, int> order;
    const int countries = g_GameManager.GetNumCountries();
    for (int i = 0; i < countries; ++i)
        if (g_GameManager.GetCountryByIndex(i) == viewer) viewerIndex = i;
    for (int i = 0; i < countries; ++i)
        order[g_GameManager.GetCountryByIndex(i)] = (i - viewerIndex + countries) % countries;
    std::stable_sort(incoming.begin(), incoming.end(), [&](const Threat &a, const Threat &b) {
        if (order[a.army->country] != order[b.army->country])
            return order[a.army->country] < order[b.army->country];
        const bool aRemote = AIStrategy::IsRemote(a.army), bRemote = AIStrategy::IsRemote(b.army);
        if (aRemote != bRemote) return aRemote;
        if (a.movement != b.movement) return a.movement > b.movement;
        return a.source->id < b.source->id;
    });
    size_t first = 0;
    bool capturingSurvivor = false;
    for (const auto &enemy : incoming) {
        int enemyHp = enemy.army->hp, movement = enemy.movement;
        while (first < hp.size() && hp[first] <= 0) ++first;
        const bool emptyBefore = first == hp.size();
        bool clearedByAttack = false;
        while (enemy.attack && movement > 0 && enemyHp > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = AIStrategy::ForecastCombat(enemy.source, enemy.position, enemy.army,
                area, stack[first], enemyHp, hp[first]);
            const bool killed = forecast.damage >= hp[first];
            hp[first] = std::max(0, hp[first] - forecast.damage);
            enemyHp -= forecast.counter;
            const auto ability = enemy.army->basicAbilities;
            if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0)
                for (size_t i = first + 1; i < hp.size(); ++i)
                    hp[i] = std::max(0, hp[i] - static_cast<int>(forecast.damage *
                        std::max(0.0f, 1.0f - (i - first) / ability->stackSplashFalloff)));
            clearedByAttack = std::none_of(hp.begin(), hp.end(), [](int value) { return value > 0; });
            if (area->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement)
                movement = 0;
            else if (!(killed && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                       first + 1 < hp.size()))
                movement -= std::max(1, ability->attackCost);
        }
        if (enemyHp > 0 && ((emptyBefore && enemy.enterEmpty) ||
            (clearedByAttack && enemy.occupyAfterAttack))) capturingSurvivor = true;
    }
    int remaining = 0;
    for (int value : hp) {
        remaining += std::max(0, value);
        if (value <= 0) ++result.expectedKilled;
    }
    result.expectedLoss = result.hp - remaining;
    result.expectedClear = result.units > 0 && remaining == 0;
    result.captureRisk = remaining == 0 && capturingSurvivor;
    if (cacheable) defenses[area->id] = result;
    return result;
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"     <<",\"sailor\":"<<d->sailor<<",\"sailorWaterAttackBonus\":"<<d->sailorWaterAttackBonus
"######],
        after: r######"     <<",\"constructionDamageChance\":"<<d->constructionDamageChance<<",\"fortSecondAttack\":"<<d->fortSecondAttack<<",\"entrenchmentStopsMovement\":"<<d->entrenchmentStopsMovement<<",\"radiusMedalBonus\":"<<d->combatRadiusMedalBonus
     <<",\"sailor\":"<<d->sailor<<",\"sailorWaterAttackBonus\":"<<d->sailorWaterAttackBonus
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"            number(reinterpret_cast<std::uintptr_t>(u->basicAbilities));
"######],
        after: r######"            number(reinterpret_cast<std::uintptr_t>(u->basicAbilities));
            number(IsConquestScenarioArmyMovementBlocked(u,id));
            if(u->basicAbilities){number(u->basicAbilities->movement);number(u->basicAbilities->minAttack);number(u->basicAbilities->maxAttack);number(u->basicAbilities->attackCost);}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r######"    out<<",\"tacticalSites\":"<<view.TacticalSites();
"######],
        after: r######"    std::vector<int> tacticalAreas;for(int id=0;id<g_Scene.areaCount;++id)if(view.visible[id])tacticalAreas.push_back(id);
    std::ostringstream tacticalState;tacticalState<<std::hex<<LlmPlanningStamp(country,tacticalAreas);
    out<<",\"tacticalState\":"<<J(tacticalState.str())<<",\"tacticalSites\":"<<view.TacticalSites();
"######,
    },
    SourcePatch {
        path: "app/src/main/java/com/easytech/wc2/LlmCommander.java",
        before: &[r######"                +state.optString("battlefield")+state.optString("ownForces")+(last==null?"":last.optString("executedCounts"));"######],
        after: r######"                +state.optString("battlefield")+state.optString("ownForces")+state.optString("tacticalState")+(last==null?"":last.optString("executedCounts"));"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r######"    bool waiting=false,dispatched=false,planned=false,resuming=false,failedBatch=false;
"######],
        after: r######"    bool waiting=false,dispatched=false,planned=false,resuming=false,failedBatch=false,needsEndReview=false;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r######"    if(progress){turn.failures=0;turn.failedBatch=false;turn.repeatedQueries=0;turn.queries.clear();
"######],
        after: r######"    if(progress){turn.failures=0;turn.failedBatch=false;turn.repeatedQueries=0;turn.queries.clear();
        if(turn.action.actionType==CountryAction::ATTACK_ACTION)turn.needsEndReview=true;
        if(turn.action.actionType==CountryAction::MOVE_ACTION){
            auto source=g_Scene.GetArea(turn.action.startAreaId);
            if(source&&source->armyCount==0)turn.needsEndReview=true;
        }
        if(turn.action.actionType==CountryAction::CARD_ACTION){
            auto owner=g_GameManager.GetCurCountry();
            auto card=owner?CObjectDef::Instance()->GetCardDef(turn.action.cardId,owner):nullptr;
            if(card&&card->type==AIR_FORCE_TYPE_CARD)turn.needsEndReview=true;
        }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r######"        if(turn.config!=configuration.load()||battleChoice!=3)return LlmTurnResult::Waiting;
        turn.requestedQueries.clear();
"######],
        after: r######"        if(turn.config!=configuration.load()||battleChoice!=3)return LlmTurnResult::Waiting;
        turn.needsEndReview=false;
        turn.requestedQueries.clear();
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r######"        if(order.type=="end"){
            turn.orders.clear();Record(country).ended=true;g_GameManager.RequestAutoSave();
"######],
        after: r######"        if(order.type=="end"){
            if(turn.needsEndReview){
                turn.orders.clear();turn.query=LlmOrder{};turn.requestedQueries.clear();
                turn.feedback+="\nreview_end: 本批发生交战、空袭或撤空驻地。尚未结束回合，请复核最新关键据点、真实战果、最后前排及仍可执行的决定性行动；原部署仍合理时直接再次end，不重放已执行军令。\n";
                WriteNativeLog("Llm","model end review country=%s round=%d batch=%d",country->id,round,turn.batch);
                BeginPlan(country);return LlmTurnResult::Waiting;
            }
            turn.orders.clear();Record(country).ended=true;g_GameManager.RequestAutoSave();
"######,
    },
];

