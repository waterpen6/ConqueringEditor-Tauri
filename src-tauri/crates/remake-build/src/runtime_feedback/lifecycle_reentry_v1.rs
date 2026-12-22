use super::SourcePatch;

const PATH: &str = "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp";
const CURRENT: &str = "void CGameManager::ClearBattle() {\n    AIStrategy::ResetCampaignPlans();\n    ResetLlmBattle();\n    ResetCountryDisplayNames();\n";
const REPEATED: &str = "void CGameManager::ClearBattle() {\n    ResetCountryDisplayNames();\n    AIStrategy::ResetCampaignPlans();\n    ResetLlmBattle();\n    ResetCountryDisplayNames();\n";
const REPEATED_AFTER_AI: &str = "void CGameManager::ClearBattle() {\n    AIStrategy::ResetCampaignPlans();\n    ResetCountryDisplayNames();\n    ResetLlmBattle();\n    ResetCountryDisplayNames();\n";

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: PATH, before: &[REPEATED, REPEATED_AFTER_AI], after: CURRENT },
];

pub(super) fn contains_applied(patch: &SourcePatch, source: &str) -> bool {
    
    
    patch.path == PATH
        && (patch.after == "void CGameManager::ClearBattle() {\n    ResetCountryDisplayNames();\n"
            || patch.after == "void CGameManager::ClearBattle() {\n    AIStrategy::ResetCampaignPlans();\n")
        && (source.matches(CURRENT).count() == 1 || source.matches(REPEATED).count() == 1
            || source.matches(REPEATED_AFTER_AI).count() == 1)
}
