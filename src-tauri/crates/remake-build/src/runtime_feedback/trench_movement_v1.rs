use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#"        ArmyDef *startAbility = startArmy->basicAbilities;

        if (startAbility->stackSplashFalloff > 0.0f) {"#],
        after: r#"        ArmyDef *startAbility = startArmy->basicAbilities;
        // Capture before combat can destroy the trench; its movement penalty still applies.
        const bool willClearMovement = targetArea->installationType == ENTRENCHMENT &&
                                       startAbility->entrenchmentStopsMovement;

        if (startAbility->stackSplashFalloff > 0.0f) {"#,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r#"            if (!this->secondAttackIndex) {

                bool willClearMovement = targetArea->installationType == ENTRENCHMENT &&
                                         startAbility->entrenchmentStopsMovement;

                bool willRestoreMovement = startAbility->retainMovementOnKill &&"#],
        after: r#"            if (!this->secondAttackIndex) {

                bool willRestoreMovement = startAbility->retainMovementOnKill &&"#,
    },
];
