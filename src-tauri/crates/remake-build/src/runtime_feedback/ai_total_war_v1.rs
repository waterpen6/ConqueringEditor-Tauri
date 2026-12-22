use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
"#####],
        after: r#####"/*
 * AI decision ideas adapted from https://github.com/jack48159/wc2-total-war
 * Revision: 2fc2e8b349859d8f9685d2fbe016c3b2dc17f544
 * MIT License
 * Copyright (c) 2026 TOM-AKA
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of the original software source code of this project (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in all
 * copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
 * SOFTWARE.
 *
 * This license covers original program source code only. Third-party artwork,
 * audio, fonts and other third-party materials retain their respective rights
 * and are excluded from this license.
 */
#include "easytech.h"
#include "AIStrategy.h"
#include "../NativeAdjacency.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    g_incomingPower.emplace(key, power);
    return power;
}
}

int ArmyPower(CArmy *army) {
"#####],
        after: r#####"    g_incomingPower.emplace(key, power);
    return power;
}

int RestValue(CArea *area, CArmy *army, int remainingMovement) {
    if (remainingMovement <= 0 || army->hp >= army->GetMaxStrength()) return 0;
    const int recovery = GetAreaRestReplenishment(area, army);
    int passiveRecovery = GetArmyAbility(army->level)->turnRecovery;
    if (army->HasCard(COMMANDER) && area->country != nullptr)
        passiveRecovery = std::max(passiveRecovery,
                GetCommanderAbility(area->country->GetCommanderLevel())->armyAbility.turnRecovery);
    const int missing = std::max(0, army->GetMaxStrength() - army->hp - std::max(0, passiveRecovery));
    const int benefit = static_cast<int>(std::min(100000LL,
            static_cast<long long>(std::min(missing, recovery)) * UnitStrategicValue(army) /
            std::max(1, army->GetMaxStrength())));
    return std::min(500, benefit * (IsHighValue(army) ? 5 : 3));
}

int SafeRestValue(CArea *area, CArmy *army, int remainingMovement, int power) {
    const int threat = IncomingPower(area->country, area);
    return static_cast<int>(static_cast<long long>(RestValue(area, army, remainingMovement)) *
            std::max(0, power - threat) / std::max(1, power));
}

int AttackValue(CArea *source, CArea *position, CArmy *army, CArea *target,
                const BattleEstimate &forecast) {
    CArmy *defender = target->GetArmy(0);
    ArmyDef *ability = army->basicAbilities;
    int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
    const bool kill = forecast.damage >= defender->hp;
    const bool survives = forecast.counter < army->hp;
    if (kill) score += 240;
    if (!survives) score -= 300 + UnitStrategicValue(army);
    if (forecast.counter == 0 && forecast.damage > 1) score += 120;
    score += std::min(400, AreaObjectiveValue(source->country, target) *
                     std::min(defender->hp, forecast.damage) / std::max(1, defender->hp));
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
        const int exposed = std::max(0, IncomingPower(source->country, target) - survivingPower);
        score -= std::min(1000, exposed);
        if (position == source) score -= DepartureRisk(source, army) / 2;
    }
    return score;
}
}

int ArmyPower(CArmy *army) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"}

int HoldValue(CArea *area, CArmy *army) {
    const int maxHp = std::max(1, army->GetMaxStrength());
    const int recovery = static_cast<int>(std::max(0LL, 100LL - army->hp * 100LL / maxHp));
    return recovery > 25 ? recovery * (IsHighValue(army) ? 4 : 2) +
            (area->GetCityLevel() > 0 ? 60 : 0) : 0;
}

int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
"#####],
        after: r#####"}

int HoldValue(CArea *area, CArmy *army) {
    return SafeRestValue(area, army, army->movement, AreaPower(area));
}

int MoveValue(CArea *source, CArea *target, CArmy *army, int movementCost) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        if (sourceDanger > 0 && threat <= defenders) score += std::min(800, sourceDanger * 2);
    }
    if (IsLowHealth(army, 0.35f) && target->country == country && threat <= defenders) {
        const int sourceThreat = IncomingPower(country, source);
        if (sourceThreat > 0) score += 400 + std::min(400, sourceThreat);
        if (target->GetCityLevel() > source->GetCityLevel()) score += 140;
    }
    return score - HoldValue(source, army);
}
"#####],
        after: r#####"        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        if (sourceDanger > 0 && threat <= defenders) score += std::min(800, sourceDanger * 2);
    }
    if (IsLowHealth(army, IsHighValue(army) ? 0.5f : 0.25f) &&
        target->country == country && threat <= defenders) {
        const int sourceDanger = IncomingPower(country, source) - AreaPower(source, army);
        if (sourceDanger > 0) score += 400 + std::min(400, sourceDanger);
    }
    if (target->country == country && threat <= defenders + ownPower) {
        score += SafeRestValue(target, army, army->movement - movementCost, defenders + ownPower);
    }
    return score - HoldValue(source, army);
}
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    }
    std::vector<PlannedAttack> attacks;
    std::map<int, long long> focusedDamage;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (source == nullptr || source->country != country || !source->info.enable) continue;
"#####],
        after: r#####"    }
    std::vector<PlannedAttack> attacks;
    std::map<int, long long> focusedDamage;
    std::map<int, int> safePreparation;
    std::map<int, int> counterRisk;
    for (int id : country->areaIdList) {
        CArea *source = g_Scene.GetArea(id);
        if (source == nullptr || source->country != country || !source->info.enable) continue;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"                attacks.push_back({source, target, army, estimate});
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    focusedDamage[targetId] += estimate.damage;
            }
        }
    }
    for (const auto &attack : attacks) {
        CArmy *defender = attack.target->GetArmy(0);
        const auto &forecast = attack.estimate;
        int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
        const bool kill = forecast.damage >= defender->hp;
        if (kill) score += 240;
        if (forecast.counter >= attack.army->hp) score -= 300 + UnitStrategicValue(attack.army);
        if (forecast.counter == 0 && forecast.damage > 1) score += 120;
        if (focusedDamage[attack.target->id] >= defender->hp && forecast.damage > 1) score += 180;
        score += std::min(400, AreaObjectiveValue(country, attack.target) *
                         std::min(defender->hp, forecast.damage) / std::max(1, defender->hp));
        if (kill && attack.target->armyCount == 1 && attack.army->basicAbilities->canOccupy &&
            !attack.army->basicAbilities->UsesAirstrikeAttack() &&
            attack.army->basicAbilities->stackSplashFalloff <= 0 &&
            attack.source->info.sea == attack.target->info.sea)
            score -= DepartureRisk(attack.source, attack.army) / 2;
        score -= HoldValue(attack.source, attack.army);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
    }
"#####],
        after: r#####"                attacks.push_back({source, target, army, estimate});
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    focusedDamage[targetId] += estimate.damage;
                if (estimate.counter == 0 && estimate.loss == 0 && estimate.damage > 1)
                    safePreparation[targetId] = std::max(safePreparation[targetId], estimate.damage);
                if (estimate.counter < army->hp && estimate.gain * 5 >= estimate.loss * 4)
                    counterRisk[targetId] = std::max(counterRisk[targetId], estimate.loss);
            }
        }
    }
    for (const auto &attack : attacks) {
        CArmy *defender = attack.target->GetArmy(0);
        const auto &forecast = attack.estimate;
        int score = AttackValue(attack.source, attack.source, attack.army, attack.target, forecast);
        if (focusedDamage[attack.target->id] >= defender->hp && forecast.damage > 1) score += 180;
        if (forecast.counter == 0 && forecast.loss == 0 && forecast.damage > 1)
            score += std::min(240, counterRisk[attack.target->id] * 2);
        else if (forecast.damage < defender->hp && safePreparation[attack.target->id] > 1)
            score -= std::min(180, forecast.loss * 2);
        score -= HoldValue(attack.source, attack.army);
        g_tacticalAttacks[attack.army].emplace_back(attack.target->id, score);
    }
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r#####"    for (int targetId : LegalAttackTargets(source, position, armyIndex)) {
        CArea *target = g_Scene.GetArea(targetId);
        BattleEstimate forecast = EstimateBattle(source, army, target, position);
        int score = std::min(180, forecast.damage * 12) + forecast.gain * 5 - forecast.loss * 4;
        if (forecast.counter >= army->hp) score -= 300 + UnitStrategicValue(army);
        const int ownPower = ArmyPower(army);
        const int survivingPower = static_cast<int>(static_cast<long long>(ownPower) *
                std::max(0, army->hp - forecast.counter) / std::max(1, army->hp));
"#####],
        after: r#####"    for (int targetId : LegalAttackTargets(source, position, armyIndex)) {
        CArea *target = g_Scene.GetArea(targetId);
        BattleEstimate forecast = EstimateBattle(source, army, target, position);
        int score = AttackValue(source, position, army, target, forecast);
        const int ownPower = ArmyPower(army);
        const int survivingPower = static_cast<int>(static_cast<long long>(ownPower) *
                std::max(0, army->hp - forecast.counter) / std::max(1, army->hp));
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"    CCountry *curCountry = this->currentCountry;
    if (curCountry == nullptr) return;

    auto stackPriority = [](CArea *area, CArmy *army) {
        if (area == nullptr || army == nullptr || army->basicAbilities == nullptr) return INT_MIN;
        int score = army->hp + army->level * 18;
        if (army->HasCard(DEFENCE)) score += 40;
        if (army->HasCard(COMMANDER)) score += 45;

        if (army->IsTransport()) score -= 1600;

"#####],
        after: r#####"    CCountry *curCountry = this->currentCountry;
    if (curCountry == nullptr) return;

    auto stackLayer = [](CArmy *army) {
        return AIStrategy::IsRemote(army) ? 0 : (army->IsTransport() ? 1 : 2);
    };
    auto stackPriority = [](CArea *area, CArmy *army) {
        if (area == nullptr || army == nullptr || army->basicAbilities == nullptr || army->hp <= 0)
            return INT_MIN;
        CFight fight;
        const auto bonuses = fight.GetArmyExtraAttackDefence(area, army);
        const int hpRatio = static_cast<int>(std::min(100LL,
                army->hp * 100LL / std::max(1, army->GetMaxStrength())));
        const double durability = army->hp /
                std::max(0.1f, army->basicAbilities->receivedDamageMultiplier);
        long long counter = (static_cast<long long>(army->basicAbilities->minAttack) +
                army->basicAbilities->maxAttack + bonuses.first * 2LL) * army->GetNumDices() / 2;
        if (army->IsTransport() || army->basicAbilities->counterMask == 0) counter = 0;
        int score = static_cast<int>(std::min(1000000.0, durability)) + hpRatio +
                std::max(0, bonuses.second) * 40 + static_cast<int>(std::min(300LL, std::max(0LL, counter)));
        if (hpRatio < 25) score -= 300;

        if (army->IsTransport()) score -= 1600;

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"
    for (int areaId: curCountry->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->armyCount <= 1) continue;
        CArmy *topArmy = area->GetArmy(0);
        if (topArmy == nullptr) continue;

"#####],
        after: r#####"
    for (int areaId: curCountry->areaIdList) {
        CArea *area = g_Scene.GetArea(areaId);
        if (area == nullptr || area->country != curCountry || !area->info.enable || area->armyCount <= 1) continue;
        CArmy *topArmy = area->GetArmy(0);
        if (topArmy == nullptr) continue;

"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        for (int index = 0; index < area->armyCount; index++) {
            CArmy *candidate = area->GetArmy(index);
            if (candidate == nullptr) continue;
            int layer = AIStrategy::IsRemote(candidate) ? 0 :
                        (candidate->IsTransport() ? 1 : 2);
            if (layer < lowestLayer) {
                lowestLayer = layer;
            } else if (layer > lowestLayer) {
"#####],
        after: r#####"        for (int index = 0; index < area->armyCount; index++) {
            CArmy *candidate = area->GetArmy(index);
            if (candidate == nullptr) continue;
            int layer = stackLayer(candidate);
            if (layer < lowestLayer) {
                lowestLayer = layer;
            } else if (layer > lowestLayer) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/CActionAI.cpp",
        before: &[r#####"        int selectedScore = topScore;
        for (int index = 1; index < area->armyCount; index++) {
            CArmy *candidate = area->GetArmy(index);
            if (candidate == nullptr) continue;
            int score = stackPriority(area, candidate);
            if (score > selectedScore) {
                selectedScore = score;
                selectedPos = index;
            }
        }
        if (selectedPos < 0) continue;
        CActionAssist *actionAssist = CActionAssist::Instance();
        actionAssist->actionNode.cardId = INVALID_CARD;
        actionAssist->actionNode.actionType = ActionNode::MOVE_FRONT_NODE;
"#####],
        after: r#####"        int selectedScore = topScore;
        for (int index = 1; index < area->armyCount; index++) {
            CArmy *candidate = area->GetArmy(index);
            if (candidate == nullptr || candidate->hp <= 0 || stackLayer(candidate) != stackLayer(topArmy)) continue;
            int score = stackPriority(area, candidate);
            if (score > selectedScore) {
                selectedScore = score;
                selectedPos = index;
            }
        }
        if (selectedPos < 0 || static_cast<long long>(selectedScore) - topScore < 20) continue;
        CActionAssist *actionAssist = CActionAssist::Instance();
        actionAssist->actionNode.cardId = INVALID_CARD;
        actionAssist->actionNode.actionType = ActionNode::MOVE_FRONT_NODE;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GameplayRules.h",
        before: &[r#####"#include <vector>
struct CGameManager;
struct CCountry;
struct CardDef;
struct ecFile;
struct CGameState;
"#####],
        after: r#####"#include <vector>
struct CGameManager;
struct CCountry;
struct CArea;
struct CArmy;
int GetAreaRestReplenishment(CArea *area, CArmy *army);
struct CardDef;
struct ecFile;
struct CGameState;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnEnd.cpp",
        before: &[r#####"    }
}

void CArea::TurnEnd() {

    int cityLevel = this->GetCityLevel();
    int industryLevel = this->GetIndustryLevel();
    int level = 0;
    int baseReplenishment = 0;
    if (cityLevel > industryLevel) {
"#####],
        after: r#####"    }
}

int GetAreaRestReplenishment(CArea *area, CArmy *army) {
    int cityLevel = area->GetCityLevel();
    int industryLevel = area->GetIndustryLevel();
    int level = 0;
    int baseReplenishment = 0;
    if (cityLevel > industryLevel) {
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnEnd.cpp",
        before: &[r#####"        level = industryLevel;
    }

    switch (this->info.areaType) {
        case CAPITAL:
            baseReplenishment = 9;
            break;
"#####],
        after: r#####"        level = industryLevel;
    }

    switch (area->info.areaType) {
        case CAPITAL:
            baseReplenishment = 9;
            break;
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnEnd.cpp",
        before: &[r#####"            break;
    }
    baseReplenishment += 3 * level;
    for (int i = 0; i < this->armyCount; ++i) {
        int replenishment = baseReplenishment;
        CArmy *theArmy = this->army[i];
        if (theArmy == nullptr) {
            continue;
        }

        if (theArmy->movement > 0) {

            if (this->info.areaType == PORT && theArmy->IsNavy()) {

                replenishment *= 2;
            }
            theArmy->AddStrength(replenishment);
        }
        replenishment = GetArmyAbility(theArmy->level)->turnRecovery;
        if ((theArmy->HasCard(COMMANDER)) != 0) {

            if (this->country != nullptr) {
"#####],
        after: r#####"            break;
    }
    baseReplenishment += 3 * level;
    if (area->info.areaType == PORT && army->IsNavy()) baseReplenishment *= 2;
    return baseReplenishment;
}

void CArea::TurnEnd() {
    for (int i = 0; i < this->armyCount; ++i) {
        CArmy *theArmy = this->army[i];
        if (theArmy == nullptr) {
            continue;
        }

        if (theArmy->movement > 0) {
            theArmy->AddStrength(GetAreaRestReplenishment(this, theArmy));
        }
        int replenishment = GetArmyAbility(theArmy->level)->turnRecovery;
        if ((theArmy->HasCard(COMMANDER)) != 0) {

            if (this->country != nullptr) {
"#####,
    },
];
