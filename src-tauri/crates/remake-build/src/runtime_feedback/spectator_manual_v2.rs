use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.h", before: &[r############"bool IsGameplaySpectator();
bool IsGameplaySpectatorFinished(CGameManager *manager);
"############], after: r############"bool IsGameplaySpectator();
void PrepareGameplaySpectatorCountry(CCountry *country);
bool InitializeGameplaySpectator(CGameManager *manager);
CCountry *GameplaySpectatorCountry();
bool IsGameplaySpectatorWaiting();
void UpdateGameplaySpectatorRound(CGameState *state);
bool AdvanceGameplaySpectatorRound();
bool IsGameplaySpectatorFinished(CGameManager *manager);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayRulesInternal.h", before: &[r############"struct LlmRecord { int round=0; std::string country,name,flag,commander,portrait,decision,speech,emotion,summary,lastAction; int moves=0,attacks=0,cards=0,rests=0,formations=0; bool ended=false,planned=false; std::vector<int> objectives; };
struct Runtime { bool initialized=false,valid=true; std::string file,player; int map=0,completedRounds=0,llmControl=-1; std::map<std::string,Amounts> stocks,lastIncome; std::map<std::string,int> collectedRounds; std::map<int,std::map<std::string,int>> buildings; std::map<std::string,GoalState> goals; std::map<std::string,std::vector<unsigned char>> icons; std::map<std::string,std::string> llmMemories; std::vector<LlmRecord> llmRecords; };
extern unsigned long runtimeRevision;
"############], after: r############"struct LlmRecord { int round=0; std::string country,name,flag,commander,portrait,decision,speech,emotion,summary,lastAction; int moves=0,attacks=0,cards=0,rests=0,formations=0; bool ended=false,planned=false; std::vector<int> objectives; };
struct Runtime { bool initialized=false,valid=true; std::string file,player; int map=0,completedRounds=0,llmControl=-1; std::map<std::string,Amounts> stocks,lastIncome; std::map<std::string,int> collectedRounds; std::map<int,std::map<std::string,int>> buildings; std::map<std::string,GoalState> goals; std::map<std::string,std::vector<unsigned char>> icons; std::map<std::string,std::string> llmMemories; std::vector<LlmRecord> llmRecords;
    std::string spectatorCountry;
    int spectatorThroughRound=0, spectatorNoticeRound=-1;
};
extern unsigned long runtimeRevision;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.cpp", before: &[r############"
void ClearGameplayRulesRuntime(){ResetLlmBattle();Gameplay::runtime=Gameplay::Runtime{};Gameplay::preparedPlayer.clear();++Gameplay::runtimeRevision;ClearStagedGameplaySave();}
void PrepareGameplayObjectivePlayer(CGameManager *manager){
"############], after: r############"
void ClearGameplayRulesRuntime(){ResetLlmBattle();PrepareGameplaySpectatorCountry(nullptr);Gameplay::runtime=Gameplay::Runtime{};Gameplay::preparedPlayer.clear();++Gameplay::runtimeRevision;ClearStagedGameplaySave();}
void PrepareGameplayObjectivePlayer(CGameManager *manager){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.cpp", before: &[r############"    if(IsGameplaySpectator())runtime.player.clear();
    if(!ValidateRuntime(manager))return false;
"############], after: r############"    if(IsGameplaySpectator())runtime.player.clear();
    if(!InitializeGameplaySpectator(manager))return false;
    if(!ValidateRuntime(manager))return false;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayVictory.cpp", before: &[r############"#include "DiplomacySystem.h"
#include <algorithm>
"############], after: r############"#include "DiplomacySystem.h"
#include "AndroidOverlayBridge.h"
#include "NativeLog.h"
#include "../simulation/SimulationRuntime.h"
#include <algorithm>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayVictory.cpp", before: &[r############"}
bool IsGameplaySpectatorFinished(CGameManager *manager){
"############], after: r############"}
namespace { std::string preparedSpectatorCountry; }
void PrepareGameplaySpectatorCountry(CCountry *country){
    if(!country)preparedSpectatorCountry.clear();
    else if(preparedSpectatorCountry.empty())preparedSpectatorCountry=country->id;
}
bool InitializeGameplaySpectator(CGameManager *manager){
    if(!IsGameplaySpectator())return true;
    auto &runtime=Gameplay::runtime;
    if(runtime.spectatorCountry.empty()){
        auto country=manager->isNewGame&&manager->gameMode==CGameManager::CONQUEST
            ? manager->FindCountry(manager->conquestPlayerCountryId) : nullptr;
        if(!country&&manager->isNewGame&&!preparedSpectatorCountry.empty())country=manager->FindCountry(preparedSpectatorCountry.c_str());
        // Legacy spectator saves did not store the selected country; retain their saved view.
        if(!country){country=manager->GetCurCountry();WriteNativeLog("Spectator","legacy observer uses saved current country");}
        if(!country)return Gameplay::Fail("spectator observer unavailable");
        runtime.spectatorCountry=country->id;
    }
    if(!manager->FindCountry(runtime.spectatorCountry.c_str()))return Gameplay::Fail("spectator observer identity");
    if(runtime.spectatorThroughRound>manager->currentTurnNumMinusOne+1)return Gameplay::Fail("spectator round identity");
    return true;
}
CCountry *GameplaySpectatorCountry(){
    return IsGameplaySpectator()?g_GameManager.FindCountry(Gameplay::runtime.spectatorCountry.c_str()):nullptr;
}
bool IsGameplaySpectatorWaiting(){
    return IsGameplaySpectator()&&!SimulationIsActive()&&!g_GameManager.result
        && Gameplay::runtime.spectatorThroughRound<g_GameManager.currentTurnNumMinusOne+1;
}
void UpdateGameplaySpectatorRound(CGameState *state){
    if(!state||!IsGameplaySpectatorWaiting())return;
    g_GameManager.AIAction=false;
    g_GameManager.SkipMode=false;
    state->HideAIProgress();
    if(Gameplay::runtime.spectatorNoticeRound==g_GameManager.currentTurnNumMinusOne
        ||IsGameplayModalOpen()||!state->guiBegin)return;
    Gameplay::runtime.spectatorNoticeRound=g_GameManager.currentTurnNumMinusOne;
    state->guiBegin->ResetData();
    state->guiBegin->Show();
    PlayGameSE(POP_WAV);
}
bool AdvanceGameplaySpectatorRound(){
    if(!IsGameplaySpectatorWaiting()||IsGameplayModalOpen())return false;
    Gameplay::runtime.spectatorThroughRound=g_GameManager.currentTurnNumMinusOne+1;
    g_GameManager.AIAction=true;
    g_GameManager.SkipMode=false;
    g_GameManager.RequestAutoSave();
    return true;
}
bool IsGameplaySpectatorFinished(CGameManager *manager){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplaySave.cpp", before: &[r############"    if(!ParseConfig(root->FirstChildElement("gameplayRules"),config))return false;
    if(auto state=root->FirstChildElement("llmState")){
"############], after: r############"    if(!ParseConfig(root->FirstChildElement("gameplayRules"),config))return false;
    if(auto state=root->FirstChildElement("spectatorState")){
        int version=0;const char *country=state->Attribute("country");
        auto scenario=config.scenarios.find(runtime.file);
        if(state->NextSiblingElement("spectatorState")||!Integer(state,"version",version,1)||version!=1
            ||!country||!*country||std::strlen(country)>64
            ||!Integer(state,"throughRound",runtime.spectatorThroughRound,INT_MAX)
            ||scenario==config.scenarios.end()||!scenario->second.spectator)return Fail("spectator save state");
        runtime.spectatorCountry=country;
    }
    if(auto state=root->FirstChildElement("llmState")){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplaySave.cpp", before: &[r############"    root->SetAttribute("player",runtime.player.c_str());
    if(runtime.llmControl>=0||!runtime.llmMemories.empty()||!runtime.llmRecords.empty()){
"############], after: r############"    root->SetAttribute("player",runtime.player.c_str());
    if(IsGameplaySpectator()){
        auto state=Child(*root,"spectatorState");state->SetAttribute("version",1);
        state->SetAttribute("country",runtime.spectatorCountry.c_str());
        state->SetAttribute("throughRound",runtime.spectatorThroughRound);
    }
    if(runtime.llmControl>=0||!runtime.llmMemories.empty()||!runtime.llmRecords.empty()){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplaySave.cpp", before: &[r############"        for(auto country:manager->allCountry)if(country&&!country->ai)return Fail("spectator save has human control");
    }
"############], after: r############"        for(auto country:manager->allCountry)if(country&&!country->ai)return Fail("spectator save has human control");
        if(!InitializeGameplaySpectator(manager))return false;
    }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUI_2.cpp", before: &[r############"void GUIBegin::ResetData() {
    easytech_ZN8GUIBegin9ResetDataEv(this);
    CCountry *country = g_GameManager.GetCurCountry();
    if (country == nullptr) return;
"############], after: r############"void GUIBegin::ResetData() {
    const int turnCountryIndex = g_GameManager.currentCountryIndex;
    CCountry *observer = GameplaySpectatorCountry();
    // The native popup initializer reads GetCurCountry; only project its read-only view.
    if (observer) for (int i = 0; i < g_GameManager.GetNumCountries(); ++i)
        if (g_GameManager.GetCountryByIndex(i) == observer) { g_GameManager.currentCountryIndex = i; break; }
    easytech_ZN8GUIBegin9ResetDataEv(this);
    g_GameManager.currentCountryIndex = turnCountryIndex;
    CCountry *country = observer ? observer : g_GameManager.GetCurCountry();
    if (country == nullptr) return;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUI_2.cpp", before: &[r############"void GUIBegin::OnRender() {
    this->buttonBank->SetVisible(IsMainHudElementVisible(MAIN_HUD_ROUND_POPUP_BANK));
    this->buttonOk->SetVisible(IsMainHudElementVisible(MAIN_HUD_ROUND_POPUP_CONFIRM));
"############], after: r############"void GUIBegin::OnRender() {
    this->buttonBank->SetVisible(!IsGameplaySpectator() && IsMainHudElementVisible(MAIN_HUD_ROUND_POPUP_BANK));
    this->buttonOk->SetVisible(IsMainHudElementVisible(MAIN_HUD_ROUND_POPUP_CONFIRM));
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUI_2.cpp", before: &[r############"    }
    CCountry *country = g_GameManager.GetCurCountry();
    const UnitMaintenanceSettlement settlement = GetLastUnitMaintenanceSettlement(country);
"############], after: r############"    }
    CCountry *country = IsGameplaySpectator() ? GameplaySpectatorCountry() : g_GameManager.GetCurCountry();
    const UnitMaintenanceSettlement settlement = GetLastUnitMaintenanceSettlement(country);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    if (ConsumeGameplaySpectatorExit()) { CStateManager::Instance()->SetCurState(MENU); return; }
    if (IsLlmBattleNoticeOpen()) return;
    UpdateGameplayHud(this);
    const bool initialDialogVisible = (guiBegin != nullptr && (guiBegin->flags & GUIElement::SHOWN))
"############], after: r############"    if (ConsumeGameplaySpectatorExit()) { CStateManager::Instance()->SetCurState(MENU); return; }
    if (IsLlmBattleNoticeOpen()) return;
    UpdateGameplaySpectatorRound(this);
    UpdateGameplayHud(this);
    const bool initialDialogVisible = (guiBegin != nullptr && (guiBegin->flags & GUIElement::SHOWN))
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    if (event->info.gui.ptr != this->gameButtonRound){
        return false;
    }
    CCountry *country = g_GameManager.GetCurCountry();
"############], after: r############"    if (event->info.gui.ptr != this->gameButtonRound){
        return false;
    }
    if (IsGameplaySpectator()) {
        if (AdvanceGameplaySpectatorRound()) {
            this->ResetTouchState();
            this->UnselectArea();
            g_Scene.newRoundFlashing = false;
            CActionAI::Instance()->InitAI();
        }
        return true;
    }
    CCountry *country = g_GameManager.GetCurCountry();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    }
    if (this->guiBegin->buttonOk == event->info.gui.ptr) {
        if (!ShouldScenarioEventsSuppressDefaultDialogue()) {
            this->checkDialogueShown();
"############], after: r############"    }
    if (this->guiBegin->buttonOk == event->info.gui.ptr) {
        if (IsGameplaySpectator()) {
            this->guiBegin->Hide();
            g_Scene.newRoundFlashing = true;
            SetChainActionMenuVisible(false);
            return true;
        }
        if (!ShouldScenarioEventsSuppressDefaultDialogue()) {
            this->checkDialogueShown();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"
    if (this->guiBegin->buttonBank == event->info.gui.ptr) {
        this->guiBank = new GUIBank();
        GUIRect tmp_rect_begin_bank = {0.0, 0.0,
"############], after: r############"
    if (this->guiBegin->buttonBank == event->info.gui.ptr) {
        if (IsGameplaySpectator()) return true;
        this->guiBank = new GUIBank();
        GUIRect tmp_rect_begin_bank = {0.0, 0.0,
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp", before: &[r############"void CGameManager::LoadBattle(const char *FileName) {
    const bool spectator = this->isNewGame && !SimulationIsActive()
"############], after: r############"void CGameManager::LoadBattle(const char *FileName) {
    PrepareGameplaySpectatorCountry(nullptr);
    const bool spectator = this->isNewGame && !SimulationIsActive()
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp", before: &[r############"                        const char *Commander = CountryElement->Attribute("commander");
                        if (spectator) country->ai = true;
"############], after: r############"                        const char *Commander = CountryElement->Attribute("commander");
                        if (!country->ai) PrepareGameplaySpectatorCountry(country);
                        if (spectator) country->ai = true;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp", before: &[r############"void CGameManager::GameUpdate(float time) {

    if (!this->localHost) {
"############], after: r############"void CGameManager::GameUpdate(float time) {
    if (IsGameplaySpectatorWaiting()) return;
    if (!this->localHost) {
"############ },
];
