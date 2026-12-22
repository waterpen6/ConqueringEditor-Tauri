use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r######"#include "easytech.h"
#include "original_easytech.h"
#include "../MedalRules.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
#include "../FogOfWar.h"
#include "../AndroidOverlayBridge.h"
#include "../NativeLog.h"
#include "../SignedTaxIncome.h"
#include "../GameplayRules.h"
#include "../../simulation/SimulationRuntime.h"
#include <android/log.h>

static const int kCountryInlineCardStateCount = VALID_CARD_COUNT + 10;
static const int kCountryMaxCardStateCount = 128;

static std::map<CCountry*, std::map<int, int>> &ExtendedCardRoundMap() {
    static std::map<CCountry*, std::map<int, int>> *cardRoundMap =
            new std::map<CCountry*, std::map<int, int>>();
    return *cardRoundMap;
"######],
        after: r######"#include "easytech.h"
#include "original_easytech.h"
#include "../MedalRules.h"
#include "../ConquestScenarioEvents.h"
#include "../DiplomacySystem.h"
#include "../FogOfWar.h"
#include "../AndroidOverlayBridge.h"
#include "../NativeLog.h"
#include "../SignedTaxIncome.h"
#include "../GameplayRules.h"
#include "../AreaMovementCost.h"
#include "../../simulation/SimulationRuntime.h"
#include <android/log.h>

static const int kCountryInlineCardStateCount = VALID_CARD_COUNT + 10;
static const int kCountryMaxCardStateCount = 128;

static std::map<CCountry*, std::map<int, int>> &ExtendedCardRoundMap() {
    static std::map<CCountry*, std::map<int, int>> *cardRoundMap =
            new std::map<CCountry*, std::map<int, int>>();
    return *cardRoundMap;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r######"        if (area_here != nullptr && !area_here->info.sea) {
            return true;
        }
    }
    return false;
}

bool CCountry::IfExistArmy() {
    for (auto i: this->areaIdList) {
        CArea *area_here = g_Scene.GetArea(i);
        if (area_here != nullptr && area_here->armyCount > 0) {
            return true;
        }
    }
    return false;
}

void CCountry::BeConquestedBy(struct CCountry *byCountry) {
    // Ownership callbacks must see both country lists updated, as for normal occupation.
    const auto conqueredAreas = this->areaIdList;
    for (auto i: conqueredAreas) {
        CArea *area_here = g_Scene.GetArea(i);
        if (area_here == nullptr) {
            continue;
        }
        area_here->ClearAllArmy();
        this->RemoveArea(i);
        if (!area_here->info.sea) {
            if (byCountry != nullptr) byCountry->AddArea(i);
            g_Scene.SetAreaCountry(i, byCountry);
        } else {
            g_Scene.SetAreaCountry(i, nullptr);
        }
    }
    this->areaIdList.clear();
    this->capitalIdList.clear();
    InvalidateDiplomacyReport();
}

"######],
        after: r######"        if (area_here != nullptr && !area_here->info.sea) {
            return true;
        }
    }
    return false;
}

bool CCountry::IfExistArmy() {
    for (auto i: this->areaIdList) {
        CArea *area_here = g_Scene.GetArea(i);
        if (GetAreaOccupiedUnitCount(area_here) > 0) {
            return true;
        }
    }
    return false;
}

void CCountry::BeConquestedBy(struct CCountry *byCountry) {
    // SetAreaCountry removes each transferred area from this country's list.
    const auto conqueredAreas = this->areaIdList;
    for (auto i: conqueredAreas) {
        CArea *area_here = g_Scene.GetArea(i);
        if (area_here == nullptr) {
            continue;
        }
        area_here->ClearAllArmy();
        if (!area_here->info.sea) {
            g_Scene.SetAreaCountry(i, byCountry);
        } else {
            g_Scene.SetAreaCountry(i, nullptr);
        }
    }
    this->areaIdList.clear();
    this->capitalIdList.clear();
    InvalidateDiplomacyReport();
}

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r######"                CCountry *attacker = Army->country != nullptr ? Army->country : this;
                CCountry *targetCountry = TargetArea->country;
                if (targetCountry != attacker) {
                    if (targetCountry != nullptr &&
                        (!CanCountryOccupyTerritory(attacker, targetCountry,
                                                    IsDiplomacyAiControlled(attacker)) ||
                         !RegisterDiplomaticOccupation(attacker, targetCountry,
                                                      "airborne occupation"))) {
                        return this->FinishAction();
                    }
                    if (targetCountry != nullptr) {
                        targetCountry->RemoveArea(action.targetAreaId);
                    }
                    attacker->AddArea(action.targetAreaId);
                    g_Scene.SetAreaCountry(action.targetAreaId, attacker);
                    if (targetCountry != nullptr && targetCountry->IsConquested()) {
                        targetCountry->BeConquestedBy(attacker);
                    }
                }
                g_Scene.Airborne(action.targetAreaId);
                TargetArea->DraftArmy(ELITE_INFANTRY);
                Army->movement -= Army->basicAbilities->attackCost;
                if (Army->movement <= 0) {
                    Army->movement = 0;
"######],
        after: r######"                CCountry *attacker = Army->country != nullptr ? Army->country : this;
                CCountry *targetCountry = TargetArea->country;
                if (targetCountry != attacker) {
                    if (targetCountry != nullptr &&
                        (!CanCountryOccupyTerritory(attacker, targetCountry,
                                                    IsDiplomacyAiControlled(attacker)) ||
                         !RegisterDiplomaticOccupation(attacker, targetCountry,
                                                      "airborne occupation"))) {
                        return this->FinishAction();
                    }
                    g_Scene.SetAreaCountry(action.targetAreaId, attacker);
                    if (targetCountry != nullptr && targetCountry->IsConquested()) {
                        targetCountry->BeConquestedBy(attacker);
                    }
                }
                g_Scene.Airborne(action.targetAreaId);
                TargetArea->DraftArmy(ELITE_INFANTRY);
                Army->movement -= Army->basicAbilities->attackCost;
                if (Army->movement <= 0) {
                    Army->movement = 0;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CCountry.cpp",
        before: &[r######"    this->areaIdList.clear();
    this->capitalIdList.clear();
    this->aoeCardTargetIdList.clear();
}

int CCountry::GetArmyCount() {
    int total = 0;
    for (auto i: this->areaIdList) {
        CArea *area = g_Scene.GetArea(i);
        if (area != nullptr) {
            total += area->armyCount;
        }
    }
    return total;
}

int CCountry::GetAreaCount() {
    int total = 0;
    for (auto i: this->areaIdList) {
        CArea *area = g_Scene.GetArea(i);
        if (area != nullptr && !area->info.sea) {
"######],
        after: r######"    this->areaIdList.clear();
    this->capitalIdList.clear();
    this->aoeCardTargetIdList.clear();
}

int CCountry::GetArmyCount() {
    int total = 0;
    for (auto i: this->areaIdList) {
        CArea *area = g_Scene.GetArea(i);
        if (area != nullptr) {
            total += GetAreaOccupiedUnitCount(area);
        }
    }
    return total;
}

int CCountry::GetAreaCount() {
    int total = 0;
    for (auto i: this->areaIdList) {
        CArea *area = g_Scene.GetArea(i);
        if (area != nullptr && !area->info.sea) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"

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
"######],
        after: r######"

#include "easytech.h"
#include "../AreaMovementCost.h"
#include "../ArmyTraits.h"
#include "../ai/AIStrategy.h"
#include "../ai/AICardPlanning.h"
#include <algorithm>

std::vector<CArmy *> GetAreaArmiesIncludingPending(const CArea *area) {
    std::vector<CArmy *> armies;
    if (area == nullptr) return armies;
    const auto append = [&](CArmy *army) {
        if (army != nullptr && std::find(armies.begin(), armies.end(), army) == armies.end()) {
            armies.push_back(army);
        }
    };
    for (int i = 0; i < area->armyCount; ++i) append(area->army[i]);
    append(area->armyDrafting);
    append(area->armyMovingIn);
    append(area->armyMovingToFront);
    return armies;
}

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
        before: &[r######"
void CArea::AddArmyCard(int ArmyIndex, int CardID) {
    if (ArmyIndex < this->armyCount) {
        if (this->army[ArmyIndex]) {
            this->army[ArmyIndex]->cards |= 1 << CardID;
        }
    }
}

void CArea::ClearAllArmy() {
    int num = this->armyCount;
    for (int i = num; i > 0; i--) {
        CArmy *army_tmp = this->army[i - 1];
        this->army[i - 1] = nullptr;
        SimulationOnUnitRemoved(army_tmp, true);
        delete army_tmp;
    }
    this->armyCount = 0;
    g_Scene.AdjacentAreasEncirclement(this->id);
}

void CArea::DelArmyCard(int ArmyIndex, int CardID) {
    if (ArmyIndex < this->armyCount) {
        if (this->army[ArmyIndex] != nullptr) {
            this->army[ArmyIndex]->cards &= ~(1 << CardID);
        }
    }
}
"######],
        after: r######"
void CArea::AddArmyCard(int ArmyIndex, int CardID) {
    if (ArmyIndex < this->armyCount) {
        if (this->army[ArmyIndex]) {
            this->army[ArmyIndex]->cards |= 1 << CardID;
        }
    }
}

void CArea::ClearAllArmy() {
    const auto armies = GetAreaArmiesIncludingPending(this);
    for (int i = 0; i < this->armyCount; ++i) this->army[i] = nullptr;
    this->armyCount = 0;
    this->armyDrafting = nullptr;
    this->armyMovingIn = nullptr;
    this->armyMovingToFront = nullptr;
    for (CArmy *army_tmp: armies) {
        SimulationOnUnitRemoved(army_tmp, true);
        delete army_tmp;
    }
    g_Scene.AdjacentAreasEncirclement(this->id);
}

void CArea::DelArmyCard(int ArmyIndex, int CardID) {
    if (ArmyIndex < this->armyCount) {
        if (this->army[ArmyIndex] != nullptr) {
            this->army[ArmyIndex]->cards &= ~(1 << CardID);
        }
    }
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"                if (!RegisterDiplomaticOccupation(movingCountry, owner, "territory movement")) {
                    WriteNativeLog("Diplomacy", "movement hostility rejected start=%d target=%d",
                                   this->id, targetArea->id);
                    return;
                }
            }
        }

        for (CArea *pathArea: pathCaptureAreas) {
            CCountry *oldCountry = pathArea->country;
            if (oldCountry != nullptr)
                oldCountry->RemoveArea(pathArea->id);
            movingCountry->AddArea(pathArea->id);
            g_Scene.SetAreaCountry(pathArea->id, movingCountry);
            if (!pathArea->info.sea && oldCountry != nullptr && oldCountry->IsConquested())
                oldCountry->BeConquestedBy(movingCountry);
        }

        if (movingCountry == targetArea->country) {

            willComplain = false;
        } else {
            willOccupy = true;
"######],
        after: r######"                if (!RegisterDiplomaticOccupation(movingCountry, owner, "territory movement")) {
                    WriteNativeLog("Diplomacy", "movement hostility rejected start=%d target=%d",
                                   this->id, targetArea->id);
                    return;
                }
            }
        }

        for (CArea *pathArea: pathCaptureAreas) {
            CCountry *oldCountry = pathArea->country;
            g_Scene.SetAreaCountry(pathArea->id, movingCountry);
            if (!pathArea->info.sea && oldCountry != nullptr && oldCountry->IsConquested())
                oldCountry->BeConquestedBy(movingCountry);
        }

        if (movingCountry == targetArea->country) {

            willComplain = false;
        } else {
            willOccupy = true;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"                if (alliedStaging || (targetCountry->ai && movingCountry->ai)) {
                    willComplain = false;
                } else{

                    if (!targetArea->info.sea && movingCountry->alliance == targetCountry->alliance) {

                        willComplain = GetRand() % 2;
                    }
                }

                targetCountry->RemoveArea(targetArea->id);
            } else {
                willComplain = false;
            }

            movingCountry->AddArea(targetArea->id);

            g_Scene.SetAreaCountry(targetArea->id, movingCountry);

            if (!targetArea->info.sea && targetCountry != nullptr && targetCountry->IsConquested() ) {
                targetCountry->BeConquestedBy(movingCountry);
            }
        }

        // Garrison replacement is one board operation: its temporary vacancy
        // must not release nearby encirclement before the replacement is drafted.
"######],
        after: r######"                if (alliedStaging || (targetCountry->ai && movingCountry->ai)) {
                    willComplain = false;
                } else{

                    if (!targetArea->info.sea && movingCountry->alliance == targetCountry->alliance) {

                        willComplain = GetRand() % 2;
                    }
                }

            } else {
                willComplain = false;
            }

            g_Scene.SetAreaCountry(targetArea->id, movingCountry);

            if (!targetArea->info.sea && targetCountry != nullptr && targetCountry->IsConquested() ) {
                targetCountry->BeConquestedBy(movingCountry);
            }
        }

        // Garrison replacement is one board operation: its temporary vacancy
        // must not release nearby encirclement before the replacement is drafted.
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r######"            !RegisterDiplomaticAreaOccupation(attacker, targetArea, "territory occupation")) {
            WriteNativeLog("Diplomacy", "occupation rejected start=%d target=%d",
                           this->id, targetArea->id);
            return;
        }
    }

    if (this->armyCount > 0) {
        bool isOccupying = false;
        if (attacker != targetCountry) {
            if (targetCountry != nullptr) {
                targetCountry->RemoveArea(targetArea->id);
            }
            attacker->AddArea(targetArea->id);
            g_Scene.SetAreaCountry(targetArea->id, attacker);
            if (targetCountry != nullptr && targetCountry->IsConquested()) {

                targetCountry->BeConquestedBy(attacker);
            }

            isOccupying = true;
        }
        this->RemoveArmy(theArmy);

"######],
        after: r######"            !RegisterDiplomaticAreaOccupation(attacker, targetArea, "territory occupation")) {
            WriteNativeLog("Diplomacy", "occupation rejected start=%d target=%d",
                           this->id, targetArea->id);
            return;
        }
    }

    if (this->armyCount > 0) {
        bool isOccupying = false;
        if (attacker != targetCountry) {
            g_Scene.SetAreaCountry(targetArea->id, attacker);
            if (targetCountry != nullptr && targetCountry->IsConquested()) {

                targetCountry->BeConquestedBy(attacker);
            }

            isOccupying = true;
        }
        this->RemoveArmy(theArmy);

"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp",
        before: &[r######"            CCountry *targetCountry = targetArea->country;

            if (targetCountry != this) {
                if (targetCountry != nullptr) {
                    const bool aiControlled = IsDiplomacyAiControlled(this);
                    if (!CanCountryOccupyTerritory(this, targetCountry, aiControlled) ||
                        !RegisterDiplomaticOccupation(this, targetCountry,
                                                     "airborne occupation")) {
                        return;
                    }
                    targetCountry->RemoveArea(targetAreaId);
                }
                AddArea(targetAreaId);
                g_Scene.SetAreaCountry(targetAreaId, this);

                if (targetCountry != nullptr && targetCountry->IsConquested())
                    targetCountry->BeConquestedBy(this);
            }
            targetArea->DraftArmy(INFANTRY);
        }

    }
    this->postCardUsage(cardDef);
"######],
        after: r######"            CCountry *targetCountry = targetArea->country;

            if (targetCountry != this) {
                if (targetCountry != nullptr) {
                    const bool aiControlled = IsDiplomacyAiControlled(this);
                    if (!CanCountryOccupyTerritory(this, targetCountry, aiControlled) ||
                        !RegisterDiplomaticOccupation(this, targetCountry,
                                                     "airborne occupation")) {
                        return;
                    }
                }
                g_Scene.SetAreaCountry(targetAreaId, this);

                if (targetCountry != nullptr && targetCountry->IsConquested())
                    targetCountry->BeConquestedBy(this);
            }
            targetArea->DraftArmy(INFANTRY);
        }

    }
    this->postCardUsage(cardDef);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/guiInteraction/CScene.cpp",
        before: &[r######"    for (int id : search.reached)
        if (search.distances[id] > 0) areaIds.push_back(id);
    std::sort(areaIds.begin(), areaIds.end());
    return areaIds;
}

void CScene::SetAreaCountry(int areaId, struct CCountry *countryIn) {
    CArea *area = this->GetArea(areaId);
    if (area != nullptr) {
        CCountry *previousCountry = area->country;
        area->country = countryIn;
        if (previousCountry != countryIn) GameplayTerritoryChanged(areaId);
        SimulationOnTerritoryChanged(areaId, previousCountry, countryIn);
        if (previousCountry != countryIn) {
            NotifyConquestScenarioTerritoryChanged(areaId, previousCountry, countryIn);
            this->AdjacentAreasEncirclement(areaId);
        }
    }
}
"######],
        after: r######"    for (int id : search.reached)
        if (search.distances[id] > 0) areaIds.push_back(id);
    std::sort(areaIds.begin(), areaIds.end());
    return areaIds;
}

void CScene::SetAreaCountry(int areaId, struct CCountry *countryIn) {
    CArea *area = this->GetArea(areaId);
    if (area != nullptr) {
        CCountry *previousCountry = area->country;
        if (previousCountry != countryIn && previousCountry != nullptr) {
            previousCountry->RemoveArea(areaId);
        }
        area->country = countryIn;
        if (countryIn != nullptr) countryIn->AddArea(areaId);
        if (previousCountry != countryIn) GameplayTerritoryChanged(areaId);
        SimulationOnTerritoryChanged(areaId, previousCountry, countryIn);
        if (previousCountry != countryIn) {
            NotifyConquestScenarioTerritoryChanged(areaId, previousCountry, countryIn);
            this->AdjacentAreasEncirclement(areaId);
        }
    }
}
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r######"                                           AreaID, g_Scene.GetNumAreas(), FileName);
                            continue;
                        }
                        CArea *area = g_Scene.GetArea(AreaID);
                        if (area != nullptr && area->info.enable) {
                            CountryStr = AreaElement->Attribute("country");
                            CCountry *country = nullptr;
                            if (CountryStr != nullptr)
                                country = FindCountry(CountryStr);
                            g_Scene.SetAreaCountry(AreaID, country);
                            if (country != nullptr)
                                country->AddArea(AreaID);
                            ConstructionStr = AreaElement->Attribute("construction");

                            ConstructionType = ConstructionStr != nullptr ? (
                                    !strcmp(ConstructionStr, "city") ? CONSTRUCTION_TYPE::CITY :
                                    !strcmp(ConstructionStr, "industry") ? CONSTRUCTION_TYPE::INDUSTRY :
                                    !strcmp(ConstructionStr, "airport") ? CONSTRUCTION_TYPE::AIRPORT :
                                    CONSTRUCTION_TYPE::NO_CONSTRUCTION)
                                                                          : CONSTRUCTION_TYPE::NO_CONSTRUCTION;
                            if (AreaElement->QueryIntAttribute("level", &ConstructionLevel) !=
                                TIXML_SUCCESS)
"######],
        after: r######"                                           AreaID, g_Scene.GetNumAreas(), FileName);
                            continue;
                        }
                        CArea *area = g_Scene.GetArea(AreaID);
                        if (area != nullptr && area->info.enable) {
                            CountryStr = AreaElement->Attribute("country");
                            CCountry *country = nullptr;
                            if (CountryStr != nullptr)
                                country = FindCountry(CountryStr);
                            g_Scene.SetAreaCountry(AreaID, country);
                            ConstructionStr = AreaElement->Attribute("construction");

                            ConstructionType = ConstructionStr != nullptr ? (
                                    !strcmp(ConstructionStr, "city") ? CONSTRUCTION_TYPE::CITY :
                                    !strcmp(ConstructionStr, "industry") ? CONSTRUCTION_TYPE::INDUSTRY :
                                    !strcmp(ConstructionStr, "airport") ? CONSTRUCTION_TYPE::AIRPORT :
                                    CONSTRUCTION_TYPE::NO_CONSTRUCTION)
                                                                          : CONSTRUCTION_TYPE::NO_CONSTRUCTION;
                            if (AreaElement->QueryIntAttribute("level", &ConstructionLevel) !=
                                TIXML_SUCCESS)
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/World.cpp",
        before: &[r######"    uint64_t randomValue = (static_cast<uint64_t>(static_cast<uint32_t>(GetRand())) << 32U) |
                           static_cast<uint32_t>(GetRand());
    return static_cast<int>(static_cast<int64_t>(minValue) +
                            static_cast<int64_t>(randomValue % range));
}

static void DestroyAreaArmies(CArea *area) {
    if (area == nullptr) {
        return;
    }
    while (area->armyCount > 0) {
        CArmy *army = area->GetArmy(0);
        if (army == nullptr) {
            break;
        }
        area->RemoveArmy(army);
        ForgetEventArmy(army);
        delete army;
    }
}

bool TransferAreaToCountry(int areaId, CCountry *targetCountry, bool transferArmies) {
    CArea *area = g_Scene.GetArea(areaId);
    if (area == nullptr) {
        return false;
    }
    if (!transferArmies) {
        DestroyAreaArmies(area);
    } else {
        for (int i = 0; i < area->armyCount; i++) {
            CArmy *army = area->GetArmy(i);
            if (army != nullptr) {
                army->country = targetCountry;
                army->movement = 0;
                army->active = false;
            }
        }
    }
    return SetConfiguredAreaOwner(areaId, targetCountry);
}

bool SetConfiguredAreaOwner(int areaId, CCountry *targetCountry) {
    CArea *area = g_Scene.GetArea(areaId);
    if (area == nullptr) return false;
    CCountry *oldCountry = area->country;
    if (oldCountry == targetCountry) {
        return true;
    }
    if (oldCountry != nullptr) {
        oldCountry->RemoveArea(areaId);
    }
    g_Scene.SetAreaCountry(areaId, targetCountry);
    if (targetCountry != nullptr) {
        targetCountry->AddArea(areaId);
    }
    g_Scene.AdjacentAreasEncirclement(areaId);
    return true;
}

bool IsCountryDefeated(CCountry *country) {
    return country != nullptr && (country->defeated || country->IsConquested());
}

CCountry *FirstCountryInAlliance(int alliance) {
    for (CCountry *country: g_GameManager.allCountry) {
        if (country != nullptr && country->alliance == alliance) return country;
"######],
        after: r######"    uint64_t randomValue = (static_cast<uint64_t>(static_cast<uint32_t>(GetRand())) << 32U) |
                           static_cast<uint32_t>(GetRand());
    return static_cast<int>(static_cast<int64_t>(minValue) +
                            static_cast<int64_t>(randomValue % range));
}

static void DestroyAreaArmies(CArea *area) {
    if (area == nullptr) {
        return;
    }
    const auto armies = GetAreaArmiesIncludingPending(area);
    area->armyDrafting = nullptr;
    area->armyMovingIn = nullptr;
    area->armyMovingToFront = nullptr;
    for (CArmy *army: armies) {
        area->RemoveArmy(army);
        ForgetEventArmy(army);
        delete army;
    }
    g_Scene.AdjacentAreasEncirclement(area->id);
}

bool TransferAreaToCountry(int areaId, CCountry *targetCountry, bool transferArmies) {
    CArea *area = g_Scene.GetArea(areaId);
    if (area == nullptr) {
        return false;
    }
    if (!transferArmies) {
        DestroyAreaArmies(area);
    } else {
        for (CArmy *army: GetAreaArmiesIncludingPending(area)) {
            army->country = targetCountry;
            army->movement = 0;
            army->active = false;
        }
    }
    return SetConfiguredAreaOwner(areaId, targetCountry);
}

bool SetConfiguredAreaOwner(int areaId, CCountry *targetCountry) {
    CArea *area = g_Scene.GetArea(areaId);
    if (area == nullptr) return false;
    g_Scene.SetAreaCountry(areaId, targetCountry);
    return true;
}

bool IsCountryDefeated(CCountry *country) {
    return country != nullptr && (country->defeated || country->IsConquested());
}

CCountry *FirstCountryInAlliance(int alliance) {
    for (CCountry *country: g_GameManager.allCountry) {
        if (country != nullptr && country->alliance == alliance) return country;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Projection.cpp",
        before: &[r######"    int definitionId;
    CCountry *country;
    bool navy;
    bool carrier;
    std::string instanceId;
};

struct ConfiguredProjectedArea {
    ConfiguredProjectedArea()
            : initialized(false), source(nullptr), country(nullptr),
              constructionType(NO_CONSTRUCTION), constructionLevel(0) {}

    bool initialized;
    CArea *source;
    CCountry *country;
    int constructionType;
    int constructionLevel;
    std::vector<ConfiguredProjectedArmy> armies;
};

typedef std::map<int, ConfiguredProjectedArea> ConfiguredProjectedAreas;

typedef std::map<CCountry *, std::vector<int> > ConfiguredProjectedCountryAreas;

typedef std::map<CCountry *, int> ConfiguredProjectedCountryAlliances;

static ConfiguredProjectedArea &ProjectedConfiguredArea(
        int areaId, ConfiguredProjectedAreas &areas) {
"######],
        after: r######"    int definitionId;
    CCountry *country;
    bool navy;
    bool carrier;
    std::string instanceId;
};

struct ConfiguredProjectedArea {
    ConfiguredProjectedArea()
            : initialized(false), source(nullptr), country(nullptr),
              constructionType(NO_CONSTRUCTION), constructionLevel(0), pendingArrival(false) {}

    bool initialized;
    CArea *source;
    CCountry *country;
    int constructionType;
    int constructionLevel;
    std::vector<ConfiguredProjectedArmy> armies;
    std::vector<ConfiguredProjectedArmy> pendingArmies;
    bool pendingArrival;
};

typedef std::map<int, ConfiguredProjectedArea> ConfiguredProjectedAreas;

typedef std::map<CCountry *, std::vector<int> > ConfiguredProjectedCountryAreas;

typedef std::map<CCountry *, int> ConfiguredProjectedCountryAlliances;

static ConfiguredProjectedArea &ProjectedConfiguredArea(
        int areaId, ConfiguredProjectedAreas &areas) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Projection.cpp",
        before: &[r######"        return projected;
    }
    projected.initialized = true;
    projected.source = g_Scene.GetArea(areaId);
    if (projected.source == nullptr) {
        return projected;
    }
    projected.country = projected.source->country;
    projected.constructionType = projected.source->info.constructionType;
    projected.constructionLevel = projected.source->info.constructionLevel;
    for (int i = 0; i < projected.source->armyCount; i++) {
        CArmy *army = projected.source->GetArmy(i);
        if (army == nullptr || army->basicAbilities == nullptr) {
            continue;
        }
        ConfiguredProjectedArmy projectedArmy;
        projectedArmy.definitionId = army->basicAbilities->id;
        projectedArmy.country = army->country;
        projectedArmy.navy = army->IsNavy();
        projectedArmy.carrier = army->HasCard(CARRIER);
        const char *instanceId = GetArmyInstanceId(army);
        projectedArmy.instanceId = instanceId != nullptr ? instanceId : "";
        projected.armies.push_back(projectedArmy);
    }
    return projected;
}

static std::vector<int> &ProjectedConfiguredCountryAreaIds(
        CCountry *country, ConfiguredProjectedCountryAreas &countryAreas) {
    std::map<CCountry *, std::vector<int> >::iterator existing = countryAreas.find(country);
    if (existing != countryAreas.end()) {
        return existing->second;
    }
"######],
        after: r######"        return projected;
    }
    projected.initialized = true;
    projected.source = g_Scene.GetArea(areaId);
    if (projected.source == nullptr) {
        return projected;
    }
    projected.country = projected.source->country;
    projected.constructionType = projected.source->info.constructionType;
    projected.constructionLevel = projected.source->info.constructionLevel;
    projected.pendingArrival = projected.source->armyMovingIn != nullptr;
    for (CArmy *army: GetAreaArmiesIncludingPending(projected.source)) {
        if (army == nullptr || army->basicAbilities == nullptr) {
            continue;
        }
        ConfiguredProjectedArmy projectedArmy;
        projectedArmy.definitionId = army->basicAbilities->id;
        projectedArmy.country = army->country;
        projectedArmy.navy = army->IsNavy();
        projectedArmy.carrier = army->HasCard(CARRIER);
        const char *instanceId = GetArmyInstanceId(army);
        projectedArmy.instanceId = instanceId != nullptr ? instanceId : "";
        if (projected.source->GetArmyIdx(army) >= 0) projected.armies.push_back(projectedArmy);
        else projected.pendingArmies.push_back(projectedArmy);
    }
    return projected;
}

static std::vector<int> &ProjectedConfiguredCountryAreaIds(
        CCountry *country, ConfiguredProjectedCountryAreas &countryAreas) {
    std::map<CCountry *, std::vector<int> >::iterator existing = countryAreas.find(country);
    if (existing != countryAreas.end()) {
        return existing->second;
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Projection.cpp",
        before: &[r######"    for (int i = 0; i < static_cast<int>(area.armies.size()); i++) {
        if (IsProjectedConfiguredArmyMatch(action, area.armies[i])) {
            indices.push_back(i);
        }
    }
}

static bool CanAppendProjectedConfiguredArmy(const ConfiguredProjectedArea &area,
                                             const ConfiguredProjectedArmy &army) {
    if (area.source == nullptr || !area.source->info.enable ||
        area.armies.size() + static_cast<size_t>(GetAreaOccupiedUnitCount(area.source) - area.source->armyCount)
            >= static_cast<size_t>(GetAreaUnitCapacity(area.source->id)) ||
        (!area.source->info.sea && army.navy) ||
        (area.source->info.sea && !army.navy && !army.carrier)) {
        return false;
    }
    int troopCount = 0;
    int navyCount = 0;
    for (const ConfiguredProjectedArmy &existing: area.armies) {
        troopCount += existing.navy ? 0 : 1;
        navyCount += existing.navy ? 1 : 0;
    }
    troopCount += army.navy ? 0 : 1;
    navyCount += army.navy ? 1 : 0;
    return IsConfiguredArmyCompositionValid(troopCount, navyCount);
}

static bool ProjectConfiguredAreaTransfer(
        const ConfiguredAction &action, ConfiguredProjectedAreas &areas,
"######],
        after: r######"    for (int i = 0; i < static_cast<int>(area.armies.size()); i++) {
        if (IsProjectedConfiguredArmyMatch(action, area.armies[i])) {
            indices.push_back(i);
        }
    }
}

static bool CanAppendProjectedConfiguredArmy(const ConfiguredProjectedArea &area,
                                             const ConfiguredProjectedArmy &army) {
    if (area.source == nullptr || !area.source->info.enable ||
        area.armies.size() + area.pendingArmies.size()
            >= static_cast<size_t>(GetAreaUnitCapacity(area.source->id)) ||
        (!area.source->info.sea && army.navy) ||
        (area.source->info.sea && !army.navy && !army.carrier)) {
        return false;
    }
    int troopCount = 0;
    int navyCount = 0;
    for (const ConfiguredProjectedArmy &existing: area.armies) {
        troopCount += existing.navy ? 0 : 1;
        navyCount += existing.navy ? 1 : 0;
    }
    for (const ConfiguredProjectedArmy &existing: area.pendingArmies) {
        troopCount += existing.navy ? 0 : 1;
        navyCount += existing.navy ? 1 : 0;
    }
    troopCount += army.navy ? 0 : 1;
    navyCount += army.navy ? 1 : 0;
    return IsConfiguredArmyCompositionValid(troopCount, navyCount);
}

static bool ProjectConfiguredAreaTransfer(
        const ConfiguredAction &action, ConfiguredProjectedAreas &areas,
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Projection.cpp",
        before: &[r######"        return false;
    }
    for (int areaId: action.areaIds) {
        ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
        if (area.source == nullptr) {
            return false;
        }
        CCountry *oldCountry = area.country;
        if (!action.transferArmies) {
            area.armies.clear();
        } else {
            for (ConfiguredProjectedArmy &army: area.armies) {
                army.country = targetCountry;
            }
        }
        if (oldCountry == targetCountry) {
            continue;
        }
        if (oldCountry != nullptr) {
            std::vector<int> &oldAreaIds =
                    ProjectedConfiguredCountryAreaIds(oldCountry, countryAreas);
            oldAreaIds.erase(std::remove(oldAreaIds.begin(), oldAreaIds.end(), areaId),
"######],
        after: r######"        return false;
    }
    for (int areaId: action.areaIds) {
        ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
        if (area.source == nullptr) {
            return false;
        }
        CCountry *oldCountry = area.country;
        if (!action.transferArmies) {
            area.armies.clear();
            area.pendingArmies.clear();
            area.pendingArrival = false;
        } else {
            for (ConfiguredProjectedArmy &army: area.armies) {
                army.country = targetCountry;
            }
            for (ConfiguredProjectedArmy &army: area.pendingArmies) {
                army.country = targetCountry;
            }
        }
        if (oldCountry == targetCountry) {
            continue;
        }
        if (oldCountry != nullptr) {
            std::vector<int> &oldAreaIds =
                    ProjectedConfiguredCountryAreaIds(oldCountry, countryAreas);
            oldAreaIds.erase(std::remove(oldAreaIds.begin(), oldAreaIds.end(), areaId),
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Projection.cpp",
        before: &[r######"            candidates = ProjectedConfiguredCountryAreaIds(candidateCountry, countryAreas);
        }
    }
    std::sort(candidates.begin(), candidates.end());
    candidates.erase(std::unique(candidates.begin(), candidates.end()), candidates.end());
    const int construction = ConfiguredConstructionType(action.construction);
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](int areaId) {
        const ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
        if (area.source == nullptr ||
            (action.candidateOwner != "any" && area.country != candidateCountry) ||
            area.source->armyMovingIn != nullptr ||
            !CanAppendProjectedConfiguredArmy(area, army)) return true;
        for (const ConfiguredProjectedArmy &existing: area.armies) {
            if (existing.country != country) return true;
        }
        if (area.country != country &&
            GetAreaOccupiedUnitCount(area.source) > area.source->armyCount) return true;
        if ((action.terrain == "land" && area.source->info.sea) ||
            (action.terrain == "sea" && !area.source->info.sea)) return true;
        if (action.emptyOnly && (!area.armies.empty() ||
            GetAreaOccupiedUnitCount(area.source) > area.source->armyCount)) return true;
        if (action.construction == "none") return area.constructionType != NO_CONSTRUCTION;
        return action.construction != "any" &&
               (area.constructionType != construction ||
                area.constructionLevel < action.minConstructionLevel);
    }), candidates.end());
    std::vector<int> plan;
    while (static_cast<int>(plan.size()) < action.count && !candidates.empty()) {
        const size_t selected = static_cast<unsigned int>(GetRand()) % candidates.size();
        const int areaId = candidates[selected];
        ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
"######],
        after: r######"            candidates = ProjectedConfiguredCountryAreaIds(candidateCountry, countryAreas);
        }
    }
    std::sort(candidates.begin(), candidates.end());
    candidates.erase(std::unique(candidates.begin(), candidates.end()), candidates.end());
    const int construction = ConfiguredConstructionType(action.construction);
    candidates.erase(std::remove_if(candidates.begin(), candidates.end(), [&](int areaId) {
        const ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
        if (area.source == nullptr ||
            (action.candidateOwner != "any" && area.country != candidateCountry) ||
            area.pendingArrival ||
            !CanAppendProjectedConfiguredArmy(area, army)) return true;
        for (const ConfiguredProjectedArmy &existing: area.armies) {
            if (existing.country != country) return true;
        }
        for (const ConfiguredProjectedArmy &existing: area.pendingArmies) {
            if (existing.country != country) return true;
        }
        if (area.country != country &&
            !area.pendingArmies.empty()) return true;
        if ((action.terrain == "land" && area.source->info.sea) ||
            (action.terrain == "sea" && !area.source->info.sea)) return true;
        if (action.emptyOnly && (!area.armies.empty() || !area.pendingArmies.empty())) return true;
        if (action.construction == "none") return area.constructionType != NO_CONSTRUCTION;
        return action.construction != "any" &&
               (area.constructionType != construction ||
                area.constructionLevel < action.minConstructionLevel);
    }), candidates.end());
    std::vector<int> plan;
    while (static_cast<int>(plan.size()) < action.count && !candidates.empty()) {
        const size_t selected = static_cast<unsigned int>(GetRand()) % candidates.size();
        const int areaId = candidates[selected];
        ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/scenario_events/Projection.cpp",
        before: &[r######"        for (int areaId = 0; areaId < g_Scene.areaCount; areaId++) {
            ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
            if (area.source != nullptr && area.constructionType == constructionType) {
                areaIds.push_back(areaId);
            }
        }
    } else {
        CCountry *country = Country(action.countryId.c_str());
        if (country == nullptr) return false;
        if (action.areaMode == "capital") {
            for (int areaId: country->capitalIdList) {
                ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
                if (area.source != nullptr && area.country == country) areaIds.push_back(areaId);
            }
        } else {
            for (int areaId: ProjectedConfiguredCountryAreaIds(country, countryAreas)) {
                ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
                if (area.source != nullptr && area.country == country) areaIds.push_back(areaId);
            }
        }
    }
    if (areaIds.empty()) return false;
    for (int areaId: areaIds) {
"######],
        after: r######"        for (int areaId = 0; areaId < g_Scene.areaCount; areaId++) {
            ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
            if (area.source != nullptr && area.constructionType == constructionType) {
                areaIds.push_back(areaId);
            }
        }
    } else {
        CCountry *country = Country(action.countryId.c_str());
        if (country == nullptr) return false;
        if (action.areaMode == "capital") {
            for (int areaId: ProjectedConfiguredCountryAreaIds(country, countryAreas)) {
                ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
                if (area.source != nullptr && area.country == country &&
                    area.source->info.areaType == CAPITAL) areaIds.push_back(areaId);
            }
        } else {
            for (int areaId: ProjectedConfiguredCountryAreaIds(country, countryAreas)) {
                ConfiguredProjectedArea &area = ProjectedConfiguredArea(areaId, areas);
                if (area.source != nullptr && area.country == country) areaIds.push_back(areaId);
            }
        }
    }
    if (areaIds.empty()) return false;
    for (int areaId: areaIds) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AreaMovementCost.h",
        before: &[r######"int GetAreaPathMovementCost(const std::vector<int>& path);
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
"######],
        after: r######"int GetAreaPathMovementCost(const std::vector<int>& path);
int GetAreaPathMovementCost(const std::vector<int>& path, const CArmy *army);
struct CArea;
bool CanArmyAdvanceAfterCombat(const CArea *source, const CArea *target, CArmy *army);
int GetAreaUnitCapacity(int areaId);
int GetAreaAttackBonus(const CArea *area);
int GetAreaDefenseBonus(const CArea *area);
bool HasAreaDefenseBonus(const CArea *area);

int GetAreaOccupiedUnitCount(const CArea *area);
std::vector<CArmy *> GetAreaArmiesIncludingPending(const CArea *area);
bool AreaHasUnitSpace(const CArea *area, int incomingCount = 1);
std::vector<int> GetAreaMovementDistances(int startAreaId, int armyIndex);
std::vector<std::pair<int, int>> GetAreaReachableMoves(int startAreaId, int armyIndex);
"######,
    },
];
