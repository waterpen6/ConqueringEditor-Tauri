use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"
void CGameState::Update(float time) {
    if (IsLlmBattleNoticeOpen()) return;
    UpdateGameplayHud(this);
"############], after: r############"
void CGameState::Update(float time) {
    if (ConsumeGameplaySpectatorExit()) { CStateManager::Instance()->SetCurState(MENU); return; }
    if (IsLlmBattleNoticeOpen()) return;
    UpdateGameplayHud(this);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"        return;
    }
    if (g_autoPlayDelegated) {
        AutoDismissDialogue(this);
    }
"############], after: r############"        return;
    }
    if (g_autoPlayDelegated || (IsGameplaySpectator() && !g_GameManager.result)) {
        AutoDismissDialogue(this);
    }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"            || (!g_autoPlayDelegated && this->guiDialogue && (this->guiDialogue->flags & (GUIElement::SHOWN))))
            break;
        if (g_GameManager.IsManipulate()) {
            float speed[2];
            this->touchInertia.Update(time);
"############], after: r############"            || (!g_autoPlayDelegated && this->guiDialogue && (this->guiDialogue->flags & (GUIElement::SHOWN))))
            break;
        if (g_GameManager.IsManipulate() || IsGameplaySpectator()) {
            float speed[2];
            this->touchInertia.Update(time);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"
    SetChainActionMenuVisible(false);
    if (g_GameManager.resultWin){
        g_GameManager.BattleVictory();
"############], after: r############"
    SetChainActionMenuVisible(false);
    if (IsGameplaySpectator() && ShowGameplaySpectatorResult()) return;
    if (g_GameManager.resultWin){
        g_GameManager.BattleVictory();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    if (event->info.gui.info == 1){
        GUIRect rect_this;
        if (g_GameManager.gameMode == CGameManager::CAMPAIGN && !ShouldScenarioEventsSuppressDefaultDialogue()){
            if (ecGraphics::Instance()->widthMode == 3){
                rect_this = {32.0, 32.0, 960.0,640.0};
"############], after: r############"    if (event->info.gui.info == 1){
        GUIRect rect_this;
        if (!IsGameplaySpectator() && g_GameManager.gameMode == CGameManager::CAMPAIGN && !ShouldScenarioEventsSuppressDefaultDialogue()){
            if (ecGraphics::Instance()->widthMode == 3){
                rect_this = {32.0, 32.0, 960.0,640.0};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"
void CGameState::PlayerCountryBegin() {
    if (HasPendingBeforeTurnNotices()) {
        g_deferredPlayerBegin = this;
"############], after: r############"
void CGameState::PlayerCountryBegin() {
    if (IsGameplaySpectator()) return;
    if (HasPendingBeforeTurnNotices()) {
        g_deferredPlayerBegin = this;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"void CGameState::ShowDialogue(const char *dialogueString, const char *commander, bool left) {

    if (SimulationIsActive() || g_autoPlayDelegated) {
        return;
    }
"############], after: r############"void CGameState::ShowDialogue(const char *dialogueString, const char *commander, bool left) {

    if (SimulationIsActive() || g_autoPlayDelegated || (IsGameplaySpectator() && !g_GameManager.result)) {
        return;
    }
"############ },
];
