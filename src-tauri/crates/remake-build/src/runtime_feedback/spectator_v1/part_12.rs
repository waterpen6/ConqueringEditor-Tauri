use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnEnd.cpp", before: &[r############"            advancedRound = true;

            if (!HasGameplayVictoryRules() && this->currentTurnNumMinusOne >= this->victoryTurn && this->gameMode != MULTIPLAYER){
                this->setGameGivenResult(false);
                CGameState *pCGameState = (CGameState *)CStateManager::Instance()->GetStatePtr(GAME);
"############], after: r############"            advancedRound = true;

            if (!IsGameplaySpectator() && !HasGameplayVictoryRules() && this->currentTurnNumMinusOne >= this->victoryTurn && this->gameMode != MULTIPLAYER){
                this->setGameGivenResult(false);
                CGameState *pCGameState = (CGameState *)CStateManager::Instance()->GetStatePtr(GAME);
"############ },
];
