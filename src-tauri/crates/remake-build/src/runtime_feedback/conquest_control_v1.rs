use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r#"                        const bool fixedControl = SameBattleText(CountryElement->Attribute("controlMode"), "fixed");
                        if (this->gameMode == CONQUEST && !fixedControl) {
                            country->ai = strcmp(country->id, conquestPlayerCountryId);
                        }"#],
        after: r#"                        const bool fixedControl = SameBattleText(CountryElement->Attribute("controlMode"), "fixed");
                        if (this->gameMode == CONQUEST) {
                            const bool selectedPlayer = !strcmp(country->id, conquestPlayerCountryId);
                            country->ai = !selectedPlayer && !(fixedControl && !country->ai);
                        }"#,
    },
];
