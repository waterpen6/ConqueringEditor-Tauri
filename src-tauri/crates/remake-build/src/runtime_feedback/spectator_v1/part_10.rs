use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameBattleStartEnd.cpp", before: &[r############"    this->result = false;
    if (!gameplayReady) { this->setGameGivenResult(false); return; }
    this->campaignRewardMedal = 0;
    this->localHost = (this->gameMode != GAME_MODE::MULTIPLAYER);
"############], after: r############"    this->result = false;
    if (!gameplayReady) { this->setGameGivenResult(false); return; }
    if (IsGameplaySpectator()) {
        for (auto country : this->allCountry) if (country) country->ai = true;
        memset(this->playerCountryName, 0, sizeof(this->playerCountryName));
    }
    this->campaignRewardMedal = 0;
    this->localHost = (this->gameMode != GAME_MODE::MULTIPLAYER);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameBattleStartEnd.cpp", before: &[r############"
bool CGameManager::CheckAndSetResult() {
    if (HasGameplayVictoryRules()) {
        const int status = EvaluateGameplayVictory(this, false);
"############], after: r############"
bool CGameManager::CheckAndSetResult() {
    if (IsGameplaySpectator()) {
        if (!IsGameplaySpectatorFinished(this)) return false;
        this->setGameGivenResult(true);
        return true;
    }
    if (HasGameplayVictoryRules()) {
        const int status = EvaluateGameplayVictory(this, false);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameBattleStartEnd.cpp", before: &[r############"
int CGameManager::GetNumVictoryStars() {

    if ( !this->resultWin )
"############], after: r############"
int CGameManager::GetNumVictoryStars() {
    if (IsGameplaySpectator()) return 0;

    if ( !this->resultWin )
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameBattleStartEnd.cpp", before: &[r############"
void CGameManager::BattleVictory() {
    if (this->gameMode != CGameManager::CAMPAIGN || this->campaignLevelId >= 80)
        return;
"############], after: r############"
void CGameManager::BattleVictory() {
    if (IsGameplaySpectator()) return;
    if (this->gameMode != CGameManager::CAMPAIGN || this->campaignLevelId >= 80)
        return;
"############ },
];
