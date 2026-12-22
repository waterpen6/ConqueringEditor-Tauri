use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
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
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
        return true;
    }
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
        return true;
    }
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/DiplomacySystem.cpp",
        before: &[r######"                   attacker->alliance, target->alliance,
                   reason != nullptr ? reason : "hostile action");
    return true;
}

bool RegisterDiplomaticOccupation(CCountry *attacker, CCountry *target, const char *reason) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!g_diplomacy.enabled ||
        !IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation != DIPLOMACY_RELATION_ALLIANCE) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
"######],
        after: r######"                   attacker->alliance, target->alliance,
                   reason != nullptr ? reason : "hostile action");
    return true;
}

bool RegisterDiplomaticOccupation(CCountry *attacker, CCountry *target, const char *reason) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    // Manual allied occupation is available even in legacy scenarios and saves.
    // Explicit cross-alliance occupation policies still apply below.
    if (!IsDiplomacyAiControlled(attacker) && AreDiplomaticAllies(attacker, target) &&
        (!g_diplomacy.enabled || attacker->alliance == target->alliance ||
         !g_diplomacy.allowAlliedOccupation)) {
        return true;
    }
    if (!g_diplomacy.enabled ||
        !IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation != DIPLOMACY_RELATION_ALLIANCE) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
"######,
    },
];
