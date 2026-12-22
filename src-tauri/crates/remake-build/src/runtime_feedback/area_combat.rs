use super::SourcePatch;

pub(super) fn would_duplicate_customized_state(patch: &SourcePatch, source: &str) -> bool {
    patch.path == "app/src/main/cpp/code/MapExtension.cpp"
        && patch.after.contains("static std::map<int, int> AreaAttackBonuses")
        && (source.contains("AreaAttackBonuses") || source.contains("GetAreaAttackBonus"))
}

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/AreaMovementCost.h",
        before: &[r####"int GetAreaUnitCapacity(int areaId);"####],
        after: r####"int GetAreaUnitCapacity(int areaId);
int GetAreaAttackBonus(const CArea *area);
int GetAreaDefenseBonus(const CArea *area);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"static std::vector<int> AreaUnitCapacities;"####],
        after: r####"static std::vector<int> AreaUnitCapacities;
static std::map<int, int> AreaAttackBonuses, AreaDefenseBonuses;

int GetAreaAttackBonus(const CArea *area) {
    if (!area) return 0;
    const auto found = AreaAttackBonuses.find(area->id);
    return found != AreaAttackBonuses.end() ? found->second : 0;
}

int GetAreaDefenseBonus(const CArea *area) {
    if (!area) return 0;
    const auto found = AreaDefenseBonuses.find(area->id);
    if (found != AreaDefenseBonuses.end()) return found->second;
    return area->installationType == FORT || area->installationType == ENTRENCHMENT
        || area->info.areaType == CAPITAL ? 1 : 0;
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"    AreaUnitCapacities.assign(this->areaCount, 4);"####],
        after: r####"    AreaUnitCapacities.assign(this->areaCount, 4);
    AreaAttackBonuses.clear();
    AreaDefenseBonuses.clear();"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/MapExtension.cpp",
        before: &[r####"                int unitCapacity = 4;"####],
        after: r####"                for (const auto &entry : {std::make_pair("attackBonus", &AreaAttackBonuses),
                                         std::make_pair("defenseBonus", &AreaDefenseBonuses)}) {
                    int bonus = 0;
                    if (!AreasElement->Attribute(entry.first)) continue;
                    if (AreasElement->QueryIntAttribute(entry.first, &bonus) == TIXML_SUCCESS
                        && bonus >= -99 && bonus <= 99) (*entry.second)[AreaID] = bonus;
                    else WriteNativeLog("AreaCombatBonus", "invalid %s map=%d area=%d", entry.first, MapID, AreaID);
                }
                int unitCapacity = 4;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightAssist.cpp",
        before: &[r####"    if ( area->installationType == FORT || area->installationType == ENTRENCHMENT || area->info.areaType == CAPITAL ) {
        armyDefence++;
    }"####],
        after: r####"    armyExtraAttack += GetAreaAttackBonus(area);
    armyDefence += GetAreaDefenseBonus(area);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r####"    damage += static_cast<long long>(GetArmyEventAttackBonus(mutableArmy)) * dice;"####],
        after: r####"    damage += static_cast<long long>(GetArmyEventAttackBonus(mutableArmy)) * dice;
    damage += static_cast<long long>(GetAreaAttackBonus(armyArea)) * dice;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AIStrategy.cpp",
        before: &[r####"    if (targetArea->installationType == FORT ||
        targetArea->installationType == ENTRENCHMENT ||
        targetArea->info.areaType == CAPITAL) targetDefence++;"####],
        after: r####"    targetDefence += GetAreaDefenseBonus(targetArea);"####,
    },
];

