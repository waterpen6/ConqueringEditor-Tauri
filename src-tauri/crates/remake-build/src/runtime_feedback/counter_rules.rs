use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"#include <map>"####],
        after: r####"#include <map>
#include <set>"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"static std::map<ArmyDef*, std::string> g_armyDefTypeNames;"####],
        after: r####"static std::map<ArmyDef*, std::string> g_armyDefTypeNames;
static std::set<const ArmyDef *> g_explicitCounterRules;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"    army->counterMask = ParseArmyCounterMask(element->Attribute("counterclasses"), army->counterMask);"####],
        after: r####"    army->counterMask = ParseArmyCounterMask(element->Attribute("counterclasses"), army->counterMask);
    if (QueryArmyAbilityBool(element, "counteroverride", false) && element->Attribute("counterclasses"))
        g_explicitCounterRules.insert(army);
    else
        g_explicitCounterRules.erase(army);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"    g_armyDefTypeNames[target] = GetArmyDefTypeName(source);"####],
        after: r####"    g_armyDefTypeNames[target] = GetArmyDefTypeName(source);
    if (HasExplicitArmyCounterRules(source)) g_explicitCounterRules.insert(target);
    else g_explicitCounterRules.erase(target);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"void ForgetArmyDefTypeName(ArmyDef *armyDef) {
    g_armyDefTypeNames.erase(armyDef);
}"####],
        after: r####"void ForgetArmyDefTypeName(ArmyDef *armyDef) {
    g_armyDefTypeNames.erase(armyDef);
    g_explicitCounterRules.erase(armyDef);
}

bool HasExplicitArmyCounterRules(const ArmyDef *armyDef) {
    return g_explicitCounterRules.count(armyDef) != 0;
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/ArmyDefs.cpp",
        before: &[r####"    g_armyDefTypeNames.clear();"####],
        after: r####"    g_armyDefTypeNames.clear();
    g_explicitCounterRules.clear();"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech/ArmyDef.h",
        before: &[r####"void ForgetArmyDefTypeName(struct ArmyDef *armyDef);"####],
        after: r####"void ForgetArmyDefTypeName(struct ArmyDef *armyDef);
bool HasExplicitArmyCounterRules(const ArmyDef *armyDef);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightAssist.cpp",
        before: &[r####"    ArmyDef *targetAbility = targetArmy->basicAbilities;"####],
        after: r####"    ArmyDef *targetAbility = targetArmy->basicAbilities;
    if (HasExplicitArmyCounterRules(targetAbility)) {
        this->canCounter = targetAbility->CanCounter(startAbility->attackClass);
        return;
    }"####,
    },
];

