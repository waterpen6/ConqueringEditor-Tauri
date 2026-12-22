use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/DiplomacySystem.cpp",
        before: &[r######"    }
    return first->alliance == second->alliance && first->alliance != NO_BELONGING;
}

bool LegacyEnemy(const CCountry *first, const CCountry *second) {
    if (first == nullptr || second == nullptr) {
        return false;
    }
    return (first->alliance != second->alliance || first->alliance == NO_BELONGING) &&
           second->alliance != NEUTRAL && second->alliance != NO_BELONGING;
}

void CollectAllianceComponent(int start, std::set<int> &members) {
    members.clear();
    if (!IsValidAlliance(start)) {
        return;
    }
    std::vector<int> queue{start};
    size_t head = 0;
    members.insert(start);
"######],
        after: r######"    }
    return first->alliance == second->alliance && first->alliance != NO_BELONGING;
}

bool LegacyEnemy(const CCountry *first, const CCountry *second) {
    if (first == nullptr || second == nullptr) {
        return false;
    }
    return (first->alliance != second->alliance || first->alliance == NO_BELONGING) &&
           second->alliance != NEUTRAL && second->alliance != NO_BELONGING;
}

bool IsNeutralCountry(const CCountry *country) {
    return country != nullptr && (country->alliance == NEUTRAL || country->alliance == NO_BELONGING);
}

void CollectAllianceComponent(int start, std::set<int> &members) {
    members.clear();
    if (!IsValidAlliance(start)) {
        return;
    }
    std::vector<int> queue{start};
    size_t head = 0;
    members.insert(start);
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/DiplomacySystem.cpp",
        before: &[r######"        return LegacyEnemy(first, second)
               ? DIPLOMACY_RELATION_WAR
               : DIPLOMACY_RELATION_PEACE;
    }
    if (first->alliance == second->alliance && first->alliance != NO_BELONGING) {
        return DIPLOMACY_RELATION_ALLIANCE;
    }
    int firstAlliance = first->alliance;
    int secondAlliance = second->alliance;
    if (!IsValidAlliance(firstAlliance) || !IsValidAlliance(secondAlliance)) {
        return DIPLOMACY_RELATION_PEACE;
    }
    DiplomaticRelationState direct = DirectRelation(firstAlliance, secondAlliance);
    if (direct == DIPLOMACY_RELATION_WAR || direct == DIPLOMACY_RELATION_ALLIANCE) {
        return direct;
    }
    if (AllianceComponentsShareWar(firstAlliance, secondAlliance)) {
        return DIPLOMACY_RELATION_WAR;
    }
    return DIPLOMACY_RELATION_PEACE;
}

bool AreDiplomaticAllies(const CCountry *first, const CCountry *second) {
    return GetDiplomaticRelation(first, second) == DIPLOMACY_RELATION_ALLIANCE;
}

bool CanCountryInitiateAttack(const CCountry *attacker, const CCountry *target,
                              bool aiControlled) {
    if (attacker == nullptr || target == nullptr || attacker == target) {
        return false;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
        return true;
"######],
        after: r######"        return LegacyEnemy(first, second)
               ? DIPLOMACY_RELATION_WAR
               : DIPLOMACY_RELATION_PEACE;
    }
    if (first->alliance == second->alliance && first->alliance != NO_BELONGING) {
        return DIPLOMACY_RELATION_ALLIANCE;
    }
    int firstAlliance = first->alliance;
    int secondAlliance = second->alliance;
    if (!IsValidAlliance(firstAlliance) || !IsValidAlliance(secondAlliance)) {
        return LegacyEnemy(first, second) ? DIPLOMACY_RELATION_WAR : DIPLOMACY_RELATION_PEACE;
    }
    DiplomaticRelationState direct = DirectRelation(firstAlliance, secondAlliance);
    if (direct == DIPLOMACY_RELATION_WAR || direct == DIPLOMACY_RELATION_ALLIANCE) {
        return direct;
    }
    if (AllianceComponentsShareWar(firstAlliance, secondAlliance)) {
        return DIPLOMACY_RELATION_WAR;
    }
    return DIPLOMACY_RELATION_PEACE;
}

bool AreDiplomaticAllies(const CCountry *first, const CCountry *second) {
    return GetDiplomaticRelation(first, second) == DIPLOMACY_RELATION_ALLIANCE;
}

bool CanCountryInitiateAttack(const CCountry *attacker, const CCountry *target,
                              bool aiControlled) {
    if (attacker == nullptr || target == nullptr || attacker == target) {
        return false;
    }
    if (!aiControlled && IsNeutralCountry(target)) {
        return true;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
        return true;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/DiplomacySystem.cpp",
        before: &[r######"}

bool CanCountryOccupyTerritory(const CCountry *attacker, const CCountry *target,
                               bool aiControlled) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!aiControlled && AreDiplomaticAllies(attacker, target)) {
        return true;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
"######],
        after: r######"}

bool CanCountryOccupyTerritory(const CCountry *attacker, const CCountry *target,
                               bool aiControlled) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!aiControlled && (AreDiplomaticAllies(attacker, target) || IsNeutralCountry(target))) {
        return true;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/DiplomacySystem.cpp",
        before: &[r######"                   firstAlliance, secondAlliance, static_cast<int>(state),
                   reason != nullptr ? reason : "unspecified");
    return true;
}

bool RegisterDiplomaticHostility(CCountry *attacker, CCountry *target, const char *reason) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
"######],
        after: r######"                   firstAlliance, secondAlliance, static_cast<int>(state),
                   reason != nullptr ? reason : "unspecified");
    return true;
}

bool RegisterDiplomaticHostility(CCountry *attacker, CCountry *target, const char *reason) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!IsDiplomacyAiControlled(attacker) && IsNeutralCountry(target)) {
        return true;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
"######,
    },
];
