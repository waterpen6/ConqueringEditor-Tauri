use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"    if (this->result) return;
    CheckConquestScenarioStateEvents();
    if (SimulationIsActive()) {
        if (!ResolvePendingConquestScenarioChoicesForSimulation()) return;
    } else if (HasPendingConquestScenarioDecision()) {
"############], after: r############"    if (this->result) return;
    CheckConquestScenarioStateEvents();
    if (SimulationIsActive() || IsGameplaySpectator()) {
        if (!ResolvePendingConquestScenarioChoicesForSimulation()) return;
    } else if (HasPendingConquestScenarioDecision()) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"    CGameState *GameState = static_cast<CGameState *>(CStateManager::Instance()->GetStatePtr(GAME));
    if (DefeatedCountry != nullptr) {
        if (!SimulationIsActive() && GameState != nullptr) {
            GameState->ShowDefeated(DefeatedCountry);
        }
        if (!SimulationIsActive()) return;
    }

    if (this->gameMode == CONQUEST && !SimulationIsActive() && Country->defeated) {
        if (this->CheckAndSetResult()) {
            if (GameState != nullptr) {
"############], after: r############"    CGameState *GameState = static_cast<CGameState *>(CStateManager::Instance()->GetStatePtr(GAME));
    if (DefeatedCountry != nullptr) {
        if (!SimulationIsActive() && !IsGameplaySpectator() && GameState != nullptr) {
            GameState->ShowDefeated(DefeatedCountry);
        }
        if (!SimulationIsActive() && !IsGameplaySpectator()) return;
    }

    if (IsGameplaySpectator() && this->CheckAndSetResult()) {
        if (GameState) { char notice[48]; GameState->spawnGUIVictory(notice); }
        return;
    }

    if ((this->gameMode == CONQUEST || IsGameplaySpectator()) && !SimulationIsActive() && Country->defeated) {
        if (this->CheckAndSetResult()) {
            if (GameState != nullptr) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"
bool CGameManager::IsManipulate() {
    CCountry * cur_country = this->GetCurCountry();
    if (cur_country){
"############], after: r############"
bool CGameManager::IsManipulate() {
    if (IsGameplaySpectator()) return false;
    CCountry * cur_country = this->GetCurCountry();
    if (cur_country){
"############ },
];
