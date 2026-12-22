use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.h", before: &[r############"#define WC2_GAMEPLAY_RULES_H
#define WC2_GAMEPLAY_RULES_VERSION 1
#define WC2_GAMEPLAY_LLM_COMMANDER_VERSION 1
#define WC2_GAMEPLAY_LLM_IDENTITY_VERSION 1
"############], after: r############"#define WC2_GAMEPLAY_RULES_H
#define WC2_GAMEPLAY_RULES_VERSION 1
#define WC2_GAMEPLAY_SPECTATOR_VERSION 1
#define WC2_GAMEPLAY_LLM_COMMANDER_VERSION 1
#define WC2_GAMEPLAY_LLM_IDENTITY_VERSION 1
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.h", before: &[r############"struct ecImage;
bool ValidateGameplayRulesForScenario(const char *file);
void RegisterGameplayBuildingCards();
bool InitializeGameplayRules(CGameManager *manager, bool loaded);
"############], after: r############"struct ecImage;
bool ValidateGameplayRulesForScenario(const char *file);
bool GameplaySpectatorForScenario(const char *file);
bool IsGameplaySpectator();
bool IsGameplaySpectatorFinished(CGameManager *manager);
bool ShowGameplaySpectatorResult();
bool ConsumeGameplaySpectatorExit();
void RegisterGameplayBuildingCards();
bool InitializeGameplayRules(CGameManager *manager, bool loaded);
"############ },
];
