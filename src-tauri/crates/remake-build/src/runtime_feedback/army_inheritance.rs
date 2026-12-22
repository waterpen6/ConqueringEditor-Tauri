use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r####"#include <unordered_set>
#include <utility>

static std::unordered_set<ArmyDef*> g_instanceArmyDefs;
static std::unordered_map<CArmy*, std::pair<int, int>> g_eventCombatBonuses;
static std::unordered_map<const CArmy*, std::string> g_instanceArmyDisplayNames;
static std::unordered_map<const CArmy*, std::string> g_instanceArmyIds;"####],
        after: r####"#include <unordered_set>
#include <utility>

static std::unordered_set<ArmyDef*> g_instanceArmyDefs;
static std::unordered_map<const CArmy*, unsigned int> g_instanceArmyOverrideMasks;
static std::unordered_map<CArmy*, std::pair<int, int>> g_eventCombatBonuses;
static std::unordered_map<const CArmy*, std::string> g_instanceArmyDisplayNames;
static std::unordered_map<const CArmy*, std::string> g_instanceArmyIds;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r####"ArmyDef* CloneArmyDefForInstance(CArmy* army, ArmyDef* source) {
    if (army == nullptr || source == nullptr) {
        return source;
    }
    ArmyDef sourceCopy = *source;
    ReleaseArmyDefForInstance(army);
    ArmyDef *copy = new ArmyDef(sourceCopy);
    g_instanceArmyDefs.insert(copy);
    army->basicAbilities = copy;
    return copy;
}

void ReleaseArmyDefForInstance(CArmy* army) {
    if (army == nullptr || army->basicAbilities == nullptr) {
        return;
    }
    auto item = g_instanceArmyDefs.find(army->basicAbilities);"####],
        after: r####"ArmyDef* CloneArmyDefForInstance(CArmy* army, ArmyDef* source) {
    if (army == nullptr || source == nullptr) {
        return source;
    }
    const unsigned int mask = GetArmyInstanceOverrideMask(army);
    ArmyDef *copy = new ArmyDef(*source);
    CopyArmyDefTypeName(copy, source);
    ReleaseArmyDefForInstance(army);
    g_instanceArmyDefs.insert(copy);
    army->basicAbilities = copy;
    SetArmyInstanceOverrideMask(army, mask);
    return copy;
}

unsigned int GetArmyInstanceOverrideMask(const CArmy *army) {
    const auto found = g_instanceArmyOverrideMasks.find(army);
    return found == g_instanceArmyOverrideMasks.end() ? 0 : found->second;
}

void SetArmyInstanceOverrideMask(const CArmy *army, unsigned int mask) {
    if (mask) g_instanceArmyOverrideMasks[army] = mask & ARMY_OVERRIDE_ALL;
    else g_instanceArmyOverrideMasks.erase(army);
}

void ReleaseArmyDefForInstance(CArmy* army) {
    g_instanceArmyOverrideMasks.erase(army);
    if (army == nullptr || army->basicAbilities == nullptr) {
        return;
    }
    auto item = g_instanceArmyDefs.find(army->basicAbilities);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r####"        return;
    }
    ArmyDef *copy = *item;
    g_instanceArmyDefs.erase(item);
    army->basicAbilities = nullptr;
    delete copy;
}"####],
        after: r####"        return;
    }
    ArmyDef *copy = *item;
    g_instanceArmyDefs.erase(item);
    ForgetArmyDefTypeName(copy);
    army->basicAbilities = nullptr;
    delete copy;
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r####"    return ((this->cards >> CardID) & 1) != 0;
}

void CArmy::Init(ArmyDef *armyDef, CCountry *country_in) {
    g_instanceArmyDisplayNames.erase(this);
    g_instanceArmyIds.erase(this);
    if (armyDef == nullptr) {
        this->basicAbilities = nullptr;"####],
        after: r####"    return ((this->cards >> CardID) & 1) != 0;
}

void CArmy::Init(ArmyDef *armyDef, CCountry *country_in) {
    g_instanceArmyOverrideMasks.erase(this);
    g_instanceArmyDisplayNames.erase(this);
    g_instanceArmyIds.erase(this);
    if (armyDef == nullptr) {
        this->basicAbilities = nullptr;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"static bool IsReservedArmyTypeId(int id) {
    return id >= 0 && id < CUSTOM_ARMY_ID_BASE;
}

static int ParseCustomArmyTypeId(const char *ArmyTypeStr) {
    if (ArmyTypeStr == nullptr || ArmyTypeStr[0] == '\0') return INFANTRY;
    if (StartsWithText(ArmyTypeStr, "customarmy")) {
        int index = ParsePositiveNumber(ArmyTypeStr + strlen("customarmy"));
        if (index > 0) {"####],
        after: r####"static bool IsReservedArmyTypeId(int id) {
    return id >= 0 && id < CUSTOM_ARMY_ID_BASE;
}

static int ParseCustomArmyTypeId(const char *ArmyTypeStr, bool createCustom) {
    if (ArmyTypeStr == nullptr || ArmyTypeStr[0] == '\0') return INFANTRY;
    if (StartsWithText(ArmyTypeStr, "customarmy")) {
        int index = ParsePositiveNumber(ArmyTypeStr + strlen("customarmy"));
        if (index > 0) {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"    auto existing = g_customArmyTypeIds.find(key);
    if (existing != g_customArmyTypeIds.end()) {
        return existing->second;
    }
    int id = g_nextNamedCustomArmyId;
    while (IsReservedArmyTypeId(id) || g_armyIdTypeNames.find(id) != g_armyIdTypeNames.end()) {
        id++;
    }"####],
        after: r####"    auto existing = g_customArmyTypeIds.find(key);
    if (existing != g_customArmyTypeIds.end()) {
        return existing->second;
    }
    if (!createCustom) return -1;
    int id = g_nextNamedCustomArmyId;
    while (IsReservedArmyTypeId(id) || g_armyIdTypeNames.find(id) != g_armyIdTypeNames.end()) {
        id++;
    }"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"    g_customArmyTypeIds[key] = id;
    return id;
}

static int ParseArmyTypeId(const char *ArmyTypeStr) {
    if (ArmyTypeStr == nullptr) return INFANTRY;
    return SameText(ArmyTypeStr, "infantry") || SameText(ArmyTypeStr, "步兵") ? INFANTRY :
           SameText(ArmyTypeStr, "panzer") || SameText(ArmyTypeStr, "装甲车") ? PANZER :
           SameText(ArmyTypeStr, "artillery") || SameText(ArmyTypeStr, "火炮") ? ARTILLERY :"####],
        after: r####"    g_customArmyTypeIds[key] = id;
    return id;
}

static int ParseArmyTypeId(const char *ArmyTypeStr, bool createCustom = true) {
    if (ArmyTypeStr == nullptr) return INFANTRY;
    return SameText(ArmyTypeStr, "infantry") || SameText(ArmyTypeStr, "步兵") ? INFANTRY :
           SameText(ArmyTypeStr, "panzer") || SameText(ArmyTypeStr, "装甲车") ? PANZER :
           SameText(ArmyTypeStr, "artillery") || SameText(ArmyTypeStr, "火炮") ? ARTILLERY :"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"           SameText(ArmyTypeStr, "bomber") || SameText(ArmyTypeStr, "轰炸机") ? BOMBER_ARMY :
           SameText(ArmyTypeStr, "airborne") || SameText(ArmyTypeStr, "空降兵") ? AIRBORNE_ARMY :
           SameText(ArmyTypeStr, "nuclearbomb") || SameText(ArmyTypeStr, "核弹") ? NUCLEAR_BOMB_ARMY :
           SameText(ArmyTypeStr, "eliteinfantry") || SameText(ArmyTypeStr, "精英步兵") ? ELITE_INFANTRY :
           ParseCustomArmyTypeId(ArmyTypeStr);
}

const char *GetArmyDefTypeName(ArmyDef *armyDef) {
    if (armyDef == nullptr) return "infantry";"####],
        after: r####"           SameText(ArmyTypeStr, "bomber") || SameText(ArmyTypeStr, "轰炸机") ? BOMBER_ARMY :
           SameText(ArmyTypeStr, "airborne") || SameText(ArmyTypeStr, "空降兵") ? AIRBORNE_ARMY :
           SameText(ArmyTypeStr, "nuclearbomb") || SameText(ArmyTypeStr, "核弹") ? NUCLEAR_BOMB_ARMY :
           SameText(ArmyTypeStr, "eliteinfantry") || SameText(ArmyTypeStr, "精英步兵") ? ELITE_INFANTRY :
           ParseCustomArmyTypeId(ArmyTypeStr, createCustom);
}

const char *GetArmyDefTypeName(ArmyDef *armyDef) {
    if (armyDef == nullptr) return "infantry";"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"           armyDef->id == AIRBORNE_ARMY ? "airborne" :
           armyDef->id == NUCLEAR_BOMB_ARMY ? "nuclearbomb" :
           armyDef->id == ELITE_INFANTRY ? "eliteinfantry" :
           "infantry";
}

float GetArmyMatchupDamageMultiplier(const ArmyDef *attacker, const ArmyDef *defender) {
    if (attacker == nullptr || defender == nullptr) return 1.0f;"####],
        after: r####"           armyDef->id == AIRBORNE_ARMY ? "airborne" :
           armyDef->id == NUCLEAR_BOMB_ARMY ? "nuclearbomb" :
           armyDef->id == ELITE_INFANTRY ? "eliteinfantry" :
           "infantry";
}

void CopyArmyDefTypeName(ArmyDef *target, ArmyDef *source) {
    g_armyDefTypeNames[target] = GetArmyDefTypeName(source);
}

void ForgetArmyDefTypeName(ArmyDef *armyDef) {
    g_armyDefTypeNames.erase(armyDef);
}

float GetArmyMatchupDamageMultiplier(const ArmyDef *attacker, const ArmyDef *defender) {
    if (attacker == nullptr || defender == nullptr) return 1.0f;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"    given_list->def = this->mapArmyDefList["others"]->def;
    given_list->defByName = this->mapArmyDefList["others"]->defByName;
}

ArmyDef* CObjectDef::GetArmyDef(int armyType, const char *countryName) {
    auto findById = [armyType](ArmyDefList *list) -> ArmyDef* {
        if (list == nullptr) return nullptr;
        auto definition = list->def.find(armyType);
        return definition != list->def.end() ? definition->second : nullptr;
    };
    for (const auto &key : ArmyCountryResourceKeys(countryName)) {
        auto country = this->mapArmyDefList.find(key);
        if (country != this->mapArmyDefList.end()) {
            ArmyDef *definition = findById(country->second);
            if (definition != nullptr) return definition;
        }
    }
    auto fallback = this->mapArmyDefList.find("others");
    return fallback != this->mapArmyDefList.end() ? findById(fallback->second) : nullptr;

}

ArmyDef* CObjectDef::GetArmyDefByName(const char *armyTypeName, const char *countryName) {
    if (armyTypeName == nullptr) {
        return this->GetArmyDef(INFANTRY, countryName);
    }
    auto findByName = [armyTypeName](ArmyDefList *list) -> ArmyDef* {
        if (list == nullptr) return nullptr;
        auto item = list->defByName.find(armyTypeName);
        if (item != list->defByName.end()) {
            return item->second;
        }
        return nullptr;
    };
    for (const auto &key : ArmyCountryResourceKeys(countryName)) {
        auto country = this->mapArmyDefList.find(key);
        if (country != this->mapArmyDefList.end()) {
            ArmyDef *countryArmy = findByName(country->second);
            if (countryArmy != nullptr) return countryArmy;
        }
    }
    if (this->mapArmyDefList.find("others") != this->mapArmyDefList.end()) {
        ArmyDef *defaultArmy = findByName(this->mapArmyDefList["others"]);
        if (defaultArmy != nullptr) return defaultArmy;
    }
    return this->GetArmyDef(ParseArmyTypeId(armyTypeName), countryName);
}"####],
        after: r####"    given_list->def = this->mapArmyDefList["others"]->def;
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
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r####"    bool hasMaxAtk = QueryBattleInt(armyElement, "maxatk", &maxAtk);
    if (!hasMaxAtk) {
        hasMaxAtk = QueryBattleInt(armyElement, "maxAttack", &maxAtk);
    }

    if (hasStrength || hasMaxHp || hasMovement || hasMinAtk || hasMaxAtk) {
        ArmyDef *instanceDef = CloneArmyDefForInstance(army, army->basicAbilities);
        if (instanceDef != nullptr) {"####],
        after: r####"    bool hasMaxAtk = QueryBattleInt(armyElement, "maxatk", &maxAtk);
    if (!hasMaxAtk) {
        hasMaxAtk = QueryBattleInt(armyElement, "maxAttack", &maxAtk);
    }
    const unsigned int overrideMask = ((hasStrength || hasMaxHp) ? ARMY_OVERRIDE_STRENGTH : 0)
            | (hasMovement ? ARMY_OVERRIDE_MOVEMENT : 0)
            | (hasMinAtk ? ARMY_OVERRIDE_MIN_ATTACK : 0)
            | (hasMaxAtk ? ARMY_OVERRIDE_MAX_ATTACK : 0);

    if (hasStrength || hasMaxHp || hasMovement || hasMinAtk || hasMaxAtk) {
        ArmyDef *instanceDef = CloneArmyDefForInstance(army, army->basicAbilities);
        if (instanceDef != nullptr) {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r####"            }
        }
    }

    if (hasMaxHp || hasStrength) {
        int instanceMaxHp = hasMaxHp ? maxHp : strength;
        army->maxHp = ClampBattleValue(instanceMaxHp, 0, 9999);
        if (!hasHp) {"####],
        after: r####"            }
        }
    }

    SetArmyInstanceOverrideMask(army, overrideMask);
    if (hasMaxHp || hasStrength) {
        int instanceMaxHp = hasMaxHp ? maxHp : strength;
        army->maxHp = ClampBattleValue(instanceMaxHp, 0, 9999);
        if (!hasHp) {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"#include <vector>

static bool g_autoSaveRequested = false;
static const int ARMY_INSTANCE_SAVE_MAGIC = 0x41525031;
static const int ARMY_INSTANCE_SAVE_VERSION = 4;
static const int ARMY_INSTANCE_EMBEDDED_MAGIC = 0x41525831;
static const int ARMY_INSTANCE_EMBEDDED_VERSION = 3;
static const int ARMY_INSTANCE_SAVE_MAX_COUNT = 20000;
static const size_t ARMY_INSTANCE_DISPLAY_NAME_BYTES = 129;
static const size_t ARMY_INSTANCE_ID_BYTES = 65;

struct ArmyInstanceOverrideHeader {
    int magic;
    int version;
    int count;
};

struct ArmyInstanceOverrideSave {
    int areaId;"####],
        after: r####"#include <vector>

static bool g_autoSaveRequested = false;
static const int ARMY_INSTANCE_SAVE_MAGIC = 0x41525031;
static const int ARMY_INSTANCE_SAVE_VERSION = 5;
static const int ARMY_INSTANCE_EMBEDDED_MAGIC = 0x41525831;
static const int ARMY_INSTANCE_EMBEDDED_VERSION = 4;
static const int ARMY_INSTANCE_SAVE_MAX_COUNT = 20000;
static const size_t ARMY_INSTANCE_DISPLAY_NAME_BYTES = 129;
static const size_t ARMY_INSTANCE_ID_BYTES = 65;

struct ArmyInstanceOverrideHeader {
    int magic;
    int version;
    int count;
};

struct ArmyInstanceOverrideSaveLegacyV4 {
    int areaId;
    int armyIndex;
    int armyType;
    int baseHp;
    int baseMovement;
    int minAttack;
    int maxAttack;
    int eventAttackBonus;
    int eventDefenceBonus;
    char displayName[ARMY_INSTANCE_DISPLAY_NAME_BYTES];
    char instanceId[ARMY_INSTANCE_ID_BYTES];
};

struct ArmyInstanceOverrideSave {
    int areaId;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"    int eventAttackBonus;
    int eventDefenceBonus;
    char displayName[ARMY_INSTANCE_DISPLAY_NAME_BYTES];
    char instanceId[ARMY_INSTANCE_ID_BYTES];
};

struct ArmyInstanceOverrideSaveLegacyV3 {
    int areaId;"####],
        after: r####"    int eventAttackBonus;
    int eventDefenceBonus;
    char displayName[ARMY_INSTANCE_DISPLAY_NAME_BYTES];
    char instanceId[ARMY_INSTANCE_ID_BYTES];
    unsigned int overrideMask = ARMY_OVERRIDE_ALL;
    char unitType[129];
};

struct ArmyInstanceOverrideSaveLegacyV3 {
    int areaId;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"    int eventAttackBonus;
    int eventDefenceBonus;
    char displayName[ARMY_INSTANCE_DISPLAY_NAME_BYTES];
};

struct ArmyInstanceOverrideSaveLegacyV2 {
    int areaId;
    int armyIndex;"####],
        after: r####"    int eventAttackBonus;
    int eventDefenceBonus;
    char displayName[ARMY_INSTANCE_DISPLAY_NAME_BYTES];
};

static_assert(sizeof(ArmyInstanceOverrideSaveLegacyV4) == 232, "legacy army extension ABI changed");
static_assert(sizeof(ArmyInstanceOverrideSave) == 368, "army inheritance extension ABI changed");

struct ArmyInstanceOverrideSaveLegacyV2 {
    int areaId;
    int armyIndex;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"    ::snprintf(item.displayName, sizeof(item.displayName), "%s", legacy.displayName);
    return item;
}

static bool FlushDocumentSave(ecFile *file) {
    if (file == nullptr || file->documentFile == nullptr) {
        return false;
    }"####],
        after: r####"    ::snprintf(item.displayName, sizeof(item.displayName), "%s", legacy.displayName);
    return item;
}

static ArmyInstanceOverrideSave UpgradeArmyInstanceOverride(
        const ArmyInstanceOverrideSaveLegacyV4 &legacy) {
    ArmyInstanceOverrideSave item{};
    item.areaId = legacy.areaId;
    item.armyIndex = legacy.armyIndex;
    item.armyType = legacy.armyType;
    item.baseHp = legacy.baseHp;
    item.baseMovement = legacy.baseMovement;
    item.minAttack = legacy.minAttack;
    item.maxAttack = legacy.maxAttack;
    item.eventAttackBonus = legacy.eventAttackBonus;
    item.eventDefenceBonus = legacy.eventDefenceBonus;
    ::snprintf(item.displayName, sizeof(item.displayName), "%s", legacy.displayName);
    ::snprintf(item.instanceId, sizeof(item.instanceId), "%s", legacy.instanceId);
    return item;
}

static bool ValidArmyInstanceOverride(const ArmyInstanceOverrideSave &item) {
    return item.areaId >= 0 && item.armyIndex >= 0 && item.armyIndex < AREA_RENDER_ARMY_LIMIT
        && (item.overrideMask & ~static_cast<unsigned int>(ARMY_OVERRIDE_ALL)) == 0
        && item.baseHp >= 0 && item.baseHp <= 9999
        && item.baseMovement >= 0 && item.baseMovement <= 99
        && item.minAttack >= 0 && item.minAttack <= 9999
        && item.maxAttack >= item.minAttack && item.maxAttack <= 9999
        && GameSave::Terminated(item.displayName) && GameSave::Terminated(item.instanceId)
        && GameSave::Terminated(item.unitType) && item.unitType[0] != '\0';
}

static bool FlushDocumentSave(ecFile *file) {
    if (file == nullptr || file->documentFile == nullptr) {
        return false;
    }"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"static void QueueArmyInstanceOverride(int areaId, int armyIndex, CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) {
        return;
    }
    ArmyDef *defaultDef = CObjectDef::Instance()->GetArmyDef(army->basicAbilities->id,
                                                             army->country != nullptr ? army->country->name : "");
    int eventAttackBonus = GetArmyEventAttackBonus(army);
    int eventDefenceBonus = GetArmyEventDefenceBonus(army);
    const char *displayName = GetArmyInstanceDisplayName(army);
    const bool hasDisplayName = displayName != nullptr && displayName[0] != '\0';
    const char *instanceId = GetArmyInstanceId(army);
    const bool hasInstanceId = instanceId != nullptr && instanceId[0] != '\0';
    if (defaultDef != nullptr && eventAttackBonus == 0 && eventDefenceBonus == 0 &&
        !hasDisplayName && !hasInstanceId &&
        defaultDef->hp == army->basicAbilities->hp &&
        defaultDef->movement == army->basicAbilities->movement &&
        defaultDef->minAttack == army->basicAbilities->minAttack &&
        defaultDef->maxAttack == army->basicAbilities->maxAttack) {
        return;
    }
    ArmyInstanceOverrideSave item{};
    item.areaId = areaId;
    item.armyIndex = armyIndex;
    item.armyType = army->basicAbilities->id;
    item.baseHp = army->basicAbilities->hp;"####],
        after: r####"static void QueueArmyInstanceOverride(int areaId, int armyIndex, CArmy *army) {
    if (army == nullptr || army->basicAbilities == nullptr) {
        return;
    }
    int eventAttackBonus = GetArmyEventAttackBonus(army);
    int eventDefenceBonus = GetArmyEventDefenceBonus(army);
    const char *displayName = GetArmyInstanceDisplayName(army);
    const bool hasDisplayName = displayName != nullptr && displayName[0] != '\0';
    const char *instanceId = GetArmyInstanceId(army);
    const bool hasInstanceId = instanceId != nullptr && instanceId[0] != '\0';
    ArmyInstanceOverrideSave item{};
    item.overrideMask = GetArmyInstanceOverrideMask(army);
    ::snprintf(item.unitType, sizeof(item.unitType), "%s", GetArmyDefTypeName(army->basicAbilities));
    item.areaId = areaId;
    item.armyIndex = armyIndex;
    item.armyType = army->basicAbilities->id;
    item.baseHp = army->basicAbilities->hp;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"    }
    EmbeddedArmyInstanceOverrideHeader header{};
    if (!file->Read(&header, sizeof(header)) ||
        header.magic != ARMY_INSTANCE_EMBEDDED_MAGIC ||
        (header.version != ARMY_INSTANCE_EMBEDDED_VERSION && header.version != 2
         && header.version != 1) ||
        header.count < 0 ||
        header.count > ARMY_INSTANCE_SAVE_MAX_COUNT) {
        return false;"####],
        after: r####"    }
    EmbeddedArmyInstanceOverrideHeader header{};
    if (!file->Read(&header, sizeof(header)) ||
        header.magic != ARMY_INSTANCE_EMBEDDED_MAGIC ||
        (header.version != ARMY_INSTANCE_EMBEDDED_VERSION && header.version != 3 && header.version != 2
         && header.version != 1) ||
        header.count < 0 ||
        header.count > ARMY_INSTANCE_SAVE_MAX_COUNT) {
        return false;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"            legacy.displayName[sizeof(legacy.displayName) - 1] = '\0';
            ArmyInstanceOverrideSave item = UpgradeArmyInstanceOverride(legacy);
            g_loadedArmyInstanceOverrides[std::make_pair(item.areaId, item.armyIndex)] = item;
        }
    } else {
        std::vector<ArmyInstanceOverrideSave> items(header.count);
        if (header.count > 0 &&
            !file->Read(items.data(), sizeof(ArmyInstanceOverrideSave) * items.size())) {"####],
        after: r####"            legacy.displayName[sizeof(legacy.displayName) - 1] = '\0';
            ArmyInstanceOverrideSave item = UpgradeArmyInstanceOverride(legacy);
            g_loadedArmyInstanceOverrides[std::make_pair(item.areaId, item.armyIndex)] = item;
        }
    } else if (header.version == 3) {
        std::vector<ArmyInstanceOverrideSaveLegacyV4> items(header.count);
        const size_t byteCount = sizeof(ArmyInstanceOverrideSaveLegacyV4) * items.size();
        if (header.count > 0 && !file->Read(items.data(), byteCount)) return false;
        if (ArmyInstanceOverrideChecksumBytes(items.data(), byteCount) != header.checksum) {
            WriteNativeLog("SaveGame", "embedded army props checksum mismatch");
            return false;
        }
        for (auto &legacy : items) {
            legacy.displayName[sizeof(legacy.displayName) - 1] = '\0';
            legacy.instanceId[sizeof(legacy.instanceId) - 1] = '\0';
            const auto item = UpgradeArmyInstanceOverride(legacy);
            g_loadedArmyInstanceOverrides[std::make_pair(item.areaId, item.armyIndex)] = item;
        }
    } else {
        std::vector<ArmyInstanceOverrideSave> items(header.count);
        if (header.count > 0 &&
            !file->Read(items.data(), sizeof(ArmyInstanceOverrideSave) * items.size())) {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"            WriteNativeLog("SaveGame", "embedded army props checksum mismatch");
            return false;
        }
        for (ArmyInstanceOverrideSave &item: items) {
            item.displayName[sizeof(item.displayName) - 1] = '\0';
            item.instanceId[sizeof(item.instanceId) - 1] = '\0';
            g_loadedArmyInstanceOverrides[std::make_pair(item.areaId, item.armyIndex)] = item;
        }
    }
    return true;
}

static void LoadArmyInstanceOverridesForGame(const char *fileName) {"####],
        after: r####"            WriteNativeLog("SaveGame", "embedded army props checksum mismatch");
            return false;
        }
        for (ArmyInstanceOverrideSave &item: items) {
            if (!ValidArmyInstanceOverride(item)
                || !g_loadedArmyInstanceOverrides.emplace(std::make_pair(item.areaId, item.armyIndex), item).second) {
                g_loadedArmyInstanceOverrides.clear();
                WriteNativeLog("SaveGame", "embedded army props invalid fields");
                return false;
            }
        }
    }
    if (header.version < ARMY_INSTANCE_EMBEDDED_VERSION)
        WriteNativeLog("SaveGame", "legacy army overrides retained version=%d count=%d", header.version, header.count);
    return true;
}

static void LoadArmyInstanceOverridesForGame(const char *fileName) {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"    }
    ArmyInstanceOverrideHeader header{};
    bool ok = file.Read(&header, sizeof(header));
    if (!ok || header.magic != ARMY_INSTANCE_SAVE_MAGIC ||
        (header.version != ARMY_INSTANCE_SAVE_VERSION && header.version != 3
         && header.version != 2 && header.version != 1) ||
        header.count < 0 || header.count > ARMY_INSTANCE_SAVE_MAX_COUNT) {
        file.Close();
        WriteNativeLog("SaveGame", "army props invalid file=%s", overrideFileName);"####],
        after: r####"    }
    ArmyInstanceOverrideHeader header{};
    bool ok = file.Read(&header, sizeof(header));
    if (!ok || header.magic != ARMY_INSTANCE_SAVE_MAGIC ||
        (header.version != ARMY_INSTANCE_SAVE_VERSION && header.version != 4 && header.version != 3
         && header.version != 2 && header.version != 1) ||
        header.count < 0 || header.count > ARMY_INSTANCE_SAVE_MAX_COUNT) {
        file.Close();
        WriteNativeLog("SaveGame", "army props invalid file=%s", overrideFileName);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"                break;
            }
            legacy.displayName[sizeof(legacy.displayName) - 1] = '\0';
            item = UpgradeArmyInstanceOverride(legacy);
        } else {
            if (!file.Read(&item, sizeof(item))) {
                break;
            }
            item.displayName[sizeof(item.displayName) - 1] = '\0';
            item.instanceId[sizeof(item.instanceId) - 1] = '\0';
        }
        g_loadedArmyInstanceOverrides[std::make_pair(item.areaId, item.armyIndex)] = item;
    }
    file.Close();
}

static void ApplyLoadedArmyInstanceOverride(int areaId, int armyIndex, CArmy *army) {"####],
        after: r####"                break;
            }
            legacy.displayName[sizeof(legacy.displayName) - 1] = '\0';
            item = UpgradeArmyInstanceOverride(legacy);
        } else if (header.version == 4) {
            ArmyInstanceOverrideSaveLegacyV4 legacy{};
            if (!file.Read(&legacy, sizeof(legacy))) break;
            legacy.displayName[sizeof(legacy.displayName) - 1] = '\0';
            legacy.instanceId[sizeof(legacy.instanceId) - 1] = '\0';
            item = UpgradeArmyInstanceOverride(legacy);
        } else {
            if (!file.Read(&item, sizeof(item))) {
                break;
            }
            if (!ValidArmyInstanceOverride(item)) break;
        }
        g_loadedArmyInstanceOverrides[std::make_pair(item.areaId, item.armyIndex)] = item;
    }
    if (g_loadedArmyInstanceOverrides.size() != static_cast<size_t>(header.count)) {
        g_loadedArmyInstanceOverrides.clear();
        WriteNativeLog("SaveGame", "army props incomplete or duplicate file=%s", overrideFileName);
    }
    if (header.version < ARMY_INSTANCE_SAVE_VERSION && !g_loadedArmyInstanceOverrides.empty())
        WriteNativeLog("SaveGame", "legacy army overrides retained file=%s version=%d", overrideFileName, header.version);
    file.Close();
}

static void ApplyLoadedArmyInstanceOverride(int areaId, int armyIndex, CArmy *army) {"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"        return;
    }
    const ArmyInstanceOverrideSave &item = found->second;
    SetArmyInstanceId(army, item.instanceId);
    if (item.armyType != army->basicAbilities->id) {
        return;
    }
    ArmyDef *instanceDef = CloneArmyDefForInstance(army, army->basicAbilities);
    if (instanceDef == nullptr) {
        return;
    }
    instanceDef->hp = ClampSaveValue(item.baseHp, 0, 9999);
    instanceDef->movement = ClampSaveValue(item.baseMovement, 0, 99);
    instanceDef->minAttack = ClampSaveValue(item.minAttack, 0, 9999);
    instanceDef->maxAttack = ClampSaveValue(item.maxAttack, 0, 9999);
    if (instanceDef->maxAttack < instanceDef->minAttack) {
        instanceDef->maxAttack = instanceDef->minAttack;
    }
    SetArmyEventCombatBonus(army,
                            ClampSaveValue(item.eventAttackBonus, -9999, 9999),
                            ClampSaveValue(item.eventDefenceBonus, -9999, 9999));
    SetArmyInstanceDisplayName(army, item.displayName);"####],
        after: r####"        return;
    }
    const ArmyInstanceOverrideSave &item = found->second;
    SetArmyInstanceId(army, item.instanceId);
    if (item.unitType[0] == '\0' && item.armyType != army->basicAbilities->id) {
        return;
    }
    if (item.overrideMask != 0) {
        ArmyDef *instanceDef = CloneArmyDefForInstance(army, army->basicAbilities);
        if (instanceDef == nullptr) return;
        if (item.overrideMask & ARMY_OVERRIDE_STRENGTH)
            instanceDef->hp = ClampSaveValue(item.baseHp, 0, 9999);
        if (item.overrideMask & ARMY_OVERRIDE_MOVEMENT)
            instanceDef->movement = ClampSaveValue(item.baseMovement, 0, 99);
        if (item.overrideMask & ARMY_OVERRIDE_MIN_ATTACK)
            instanceDef->minAttack = ClampSaveValue(item.minAttack, 0, 9999);
        if (item.overrideMask & ARMY_OVERRIDE_MAX_ATTACK)
            instanceDef->maxAttack = ClampSaveValue(item.maxAttack, 0, 9999);
        if (instanceDef->maxAttack < instanceDef->minAttack)
            instanceDef->maxAttack = instanceDef->minAttack;
    }
    SetArmyInstanceOverrideMask(army, item.overrideMask);
    if (!(item.overrideMask & ARMY_OVERRIDE_STRENGTH)) army->ResetMaxStrength(true);
    SetArmyEventCombatBonus(army,
                            ClampSaveValue(item.eventAttackBonus, -9999, 9999),
                            ClampSaveValue(item.eventDefenceBonus, -9999, 9999));
    SetArmyInstanceDisplayName(army, item.displayName);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r####"    this->installationType = (INSTALLATION_TYPE) (saveAreaInfo->installationType);
    if (this->country != nullptr) {

        for (int i = 0; i < saveAreaInfo->armyCount; i++) {
            ArmyDef *armyDef = CObjectDef::Instance()->GetArmyDef(saveAreaInfo->army[i].id, country->name);
            if (armyDef == nullptr) {
                continue;
            }
            auto Army = new CArmy();"####],
        after: r####"    this->installationType = (INSTALLATION_TYPE) (saveAreaInfo->installationType);
    if (this->country != nullptr) {

        for (int i = 0; i < saveAreaInfo->armyCount; i++) {
            const auto saved = g_loadedArmyInstanceOverrides.find(std::make_pair(saveAreaInfo->id, i));
            const char *unitType = saved != g_loadedArmyInstanceOverrides.end() ? saved->second.unitType : "";
            ArmyDef *armyDef = unitType[0] != '\0'
                    ? CObjectDef::Instance()->GetArmyDefByName(unitType, country->name)
                    : CObjectDef::Instance()->GetArmyDef(saveAreaInfo->army[i].id, country->name);
            if (armyDef == nullptr) {
                continue;
            }
            auto Army = new CArmy();"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameSaveBattle2Xml.cpp",
        before: &[r####"                    new_army->SetAttribute("displayName", displayName);
                }
                new_army->SetAttribute("level", army_here->level);
                new_army->SetAttribute("cards", army_here->cards);
                new_army->SetAttribute("strength", army_here->basicAbilities->hp);
                new_army->SetAttribute("hp", army_here->hp);
                new_army->SetAttribute("maxhp", army_here->maxHp);
                new_army->SetAttribute("movement", army_here->basicAbilities->movement);
                new_army->SetAttribute("minatk", army_here->basicAbilities->minAttack);
                new_army->SetAttribute("maxatk", army_here->basicAbilities->maxAttack);
                new_army->SetAttribute("morale", army_here->morale);
                new_army->SetAttribute("moraleupturn", army_here->moraleUpTurn);
                new_area->LinkEndChild(new_army);
            }"####],
        after: r####"                    new_army->SetAttribute("displayName", displayName);
                }
                new_army->SetAttribute("level", army_here->level);
                new_army->SetAttribute("cards", army_here->cards);
                const unsigned int overrides = GetArmyInstanceOverrideMask(army_here);
                if (overrides & ARMY_OVERRIDE_STRENGTH)
                    new_army->SetAttribute("strength", army_here->basicAbilities->hp);
                new_army->SetAttribute("hp", army_here->hp);
                if (overrides & ARMY_OVERRIDE_STRENGTH)
                    new_army->SetAttribute("maxhp", army_here->maxHp);
                if (overrides & ARMY_OVERRIDE_MOVEMENT)
                    new_army->SetAttribute("movement", army_here->basicAbilities->movement);
                if (overrides & ARMY_OVERRIDE_MIN_ATTACK)
                    new_army->SetAttribute("minatk", army_here->basicAbilities->minAttack);
                if (overrides & ARMY_OVERRIDE_MAX_ATTACK)
                    new_army->SetAttribute("maxatk", army_here->basicAbilities->maxAttack);
                new_army->SetAttribute("morale", army_here->morale);
                new_army->SetAttribute("moraleupturn", army_here->moraleUpTurn);
                new_area->LinkEndChild(new_army);
            }"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech/CArmy.h",
        before: &[r####"int GetVisibleMovement();
END_STRUCT

struct ArmyDef* CloneArmyDefForInstance(struct CArmy* army, struct ArmyDef* source);
void ReleaseArmyDefForInstance(struct CArmy* army);
void SetArmyEventCombatBonus(struct CArmy* army, int attackBonus, int defenceBonus);
int GetArmyEventAttackBonus(struct CArmy* army);
int GetArmyEventDefenceBonus(struct CArmy* army);"####],
        after: r####"int GetVisibleMovement();
END_STRUCT

struct ArmyDef* CloneArmyDefForInstance(struct CArmy* army, struct ArmyDef* source);
enum ArmyInstanceOverrideMask {
    ARMY_OVERRIDE_STRENGTH = 1,
    ARMY_OVERRIDE_MOVEMENT = 2,
    ARMY_OVERRIDE_MIN_ATTACK = 4,
    ARMY_OVERRIDE_MAX_ATTACK = 8,
    ARMY_OVERRIDE_ALL = 15
};
unsigned int GetArmyInstanceOverrideMask(const struct CArmy* army);
void SetArmyInstanceOverrideMask(const struct CArmy* army, unsigned int mask);
void ReleaseArmyDefForInstance(struct CArmy* army);
void SetArmyEventCombatBonus(struct CArmy* army, int attackBonus, int defenceBonus);
int GetArmyEventAttackBonus(struct CArmy* army);
int GetArmyEventDefenceBonus(struct CArmy* army);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech/ArmyDef.h",
        before: &[r####"    bool CanCounter(ARMY_ATTACK_CLASS incomingAttackClass);
};

const char *GetArmyDefTypeName(struct ArmyDef *armyDef);
float GetArmyMatchupDamageMultiplier(const ArmyDef *attacker, const ArmyDef *defender);

#endif"####],
        after: r####"    bool CanCounter(ARMY_ATTACK_CLASS incomingAttackClass);
};

const char *GetArmyDefTypeName(struct ArmyDef *armyDef);
void CopyArmyDefTypeName(struct ArmyDef *target, struct ArmyDef *source);
void ForgetArmyDefTypeName(struct ArmyDef *armyDef);
float GetArmyMatchupDamageMultiplier(const ArmyDef *attacker, const ArmyDef *defender);

#endif"####,
    },
];
