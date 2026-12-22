use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.h", before: &[r############"bool GameplaySpectatorForScenario(const char *file);
bool IsGameplaySpectator();
"############], after: r############"bool GameplaySpectatorForScenario(const char *file);
void ResetGameplayModeEntry();
int PrepareGameplayModeEntry();
bool IsGameplaySpectatorSelected();
bool IsGameplaySpectator();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.cpp", before: &[r############"    const auto s=CurrentScenario();if(s&&s->map!=runtime.map)return Fail("runtime map mismatch");
    if(!loaded&&s){
"############], after: r############"    const auto s=CurrentScenario();if(s&&s->map!=runtime.map)return Fail("runtime map mismatch");
    if(!loaded&&s&&s->spectator&&!SimulationIsActive()&&manager->gameMode!=CGameManager::MULTIPLAYER
        &&!IsGameplaySpectatorSelected()){
        // Persist the chosen mode in this session's rules snapshot, never in project assets.
        config.scenarios[runtime.file].spectator=false;
        TiXmlDocument xml;xml.Parse(config.xml.c_str(),nullptr,TIXML_ENCODING_UTF8);
        auto root=xml.FirstChildElement("gameplayRules");if(!root)return Fail("entry mode snapshot");
        for(auto e=root->FirstChildElement("scenarios");e;e=e->NextSiblingElement("scenarios"))if(Text(e,"file")==runtime.file)
            while(auto node=e->FirstChildElement("spectator"))e->RemoveChild(node);
        config.xml=XmlString(root);if(config.xml.empty())return Fail("entry mode snapshot size");
    }
    if(!loaded&&s){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r############"#include "LlmCommander.h"
#include <chrono>
"############], after: r############"#include "LlmCommander.h"
#include "GameplayRules.h"
#include <chrono>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r############"static bool preparingCommander = false;
static bool mapVersionReady = true;
"############], after: r############"static bool preparingCommander = false;
static bool preparingMode = false;
static bool mapVersionReady = true;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r############"    preparingCommander = false;
    if (g_GameManager.isNewGame) {
"############], after: r############"    preparingCommander = false;
    preparingMode = false;
    ResetGameplayModeEntry();
    if (g_GameManager.isNewGame) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r############"void CLoadState::Render() {
    if (preparingMap) {
"############], after: r############"void CLoadState::Render() {
    if (preparingMode) {
        const int choice = PrepareGameplayModeEntry();
        if (choice < 0) {
            preparingMode = false;
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName, "game mode selection unavailable; please retry entry");
            return;
        }
        if (choice > 0) {
            preparingMode = false;
            Event begin{}; begin.type = Event::GUI; begin.info.gui.type = Event::Info::GUIInfo::FADE_IN;
            this->OnEvent(begin);
            return;
        }
    }
    if (preparingMap) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CLoadState.cpp", before: &[r############"bool CLoadState::OnEvent(const struct Event &event) {
    if ( event.type !=Event::GUI )
        return false;
    if (event.info.gui.type == Event::Info::GUIInfo::FADE_IN ) {
        if (preparingMap || preparingCommander || this->gameInited) return true;
        if (!mapVersionReady) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName, "invalid map version");
            return true;
        }
        const char *scenarioFailure = nullptr;
        const char *conquestPlayer = !SimulationIsActive()
                && g_GameManager.gameMode == CGameManager::CONQUEST
                ? g_GameManager.conquestPlayerCountryId : nullptr;
        if (g_GameManager.isNewGame && (!IsScenarioReadyToStart(
                SimulationScenarioPath(g_GameManager.battleFileName),
                !SimulationIsActive() && g_GameManager.gameMode == CGameManager::CAMPAIGN,
                &scenarioFailure, conquestPlayer)
                || !PrepareScenarioMapVersion(SimulationScenarioPath(g_GameManager.battleFileName)))) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName,
                                   scenarioFailure != nullptr ? scenarioFailure : "invalid map version");
            return true;
        }
        if (!g_GameManager.isNewGame && !IsGameSaveReadable(g_GameManager.loadFileName)) {
            CStateManager::Instance()->SetCurState(MENU);
            return true;
        }
        CGameState* pCGameState = (CGameState*)CStateManager::Instance()->GetStatePtr(GAME);

        pCGameState->InitGame();

        if (!SimulationIsActive() && g_GameManager.isNewGame &&
            g_GameManager.gameMode != CGameManager::MULTIPLAYER &&
            g_GameManager.gameMode != CGameManager::TUTORIAL) {
            CCountry *country = g_GameManager.GetCurCountry();
            if (country && !country->ai) {
                const int areaId = country->GetHighestValueArea();
                if (areaId >= 0 && !IsAreaFogged(BuildFogOfWarFrame(&g_Scene), areaId))
                    g_Scene.MoveCameraToArea(areaId);
            }
        }
        PrepareMapFlagRegions(&g_Scene);
        preparingMap = !SimulationIsActive();
        this->waitedAfterGameInited = 0;
        this->gameInited = !preparingMap;
        return true;
    } else if ( event.info.gui.type== Event::Info::GUIInfo::FADE_OUT){
        if (preparingMap || !this->gameInited) return true;
        CStateManager::Instance()->SetCurState(GAME);

        return true;

    }
    return false;
}
"############], after: r############"bool CLoadState::OnEvent(const struct Event &event) {
    if ( event.type !=Event::GUI )
        return false;
    if (event.info.gui.type == Event::Info::GUIInfo::FADE_IN ) {
        if (preparingMode || preparingMap || preparingCommander || this->gameInited) return true;
        if (!mapVersionReady) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName, "invalid map version");
            return true;
        }
        const char *scenarioFailure = nullptr;
        const char *conquestPlayer = !SimulationIsActive()
                && g_GameManager.gameMode == CGameManager::CONQUEST
                ? g_GameManager.conquestPlayerCountryId : nullptr;
        if (g_GameManager.isNewGame && (!IsScenarioReadyToStart(
                SimulationScenarioPath(g_GameManager.battleFileName),
                !SimulationIsActive() && g_GameManager.gameMode == CGameManager::CAMPAIGN,
                &scenarioFailure, conquestPlayer)
                || !PrepareScenarioMapVersion(SimulationScenarioPath(g_GameManager.battleFileName)))) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName,
                                   scenarioFailure != nullptr ? scenarioFailure : "invalid map version");
            return true;
        }
        if (!g_GameManager.isNewGame && !IsGameSaveReadable(g_GameManager.loadFileName)) {
            CStateManager::Instance()->SetCurState(MENU);
            return true;
        }
        const int modeChoice = PrepareGameplayModeEntry();
        if (modeChoice < 0) {
            CStateManager::Instance()->SetCurState(MENU);
            ShowUnavailableScenario(g_GameManager.battleFileName, "game mode selection unavailable; please retry entry");
            return true;
        }
        if (modeChoice == 0) { preparingMode = true; return true; }
        CGameState* pCGameState = (CGameState*)CStateManager::Instance()->GetStatePtr(GAME);

        pCGameState->InitGame();

        if (!SimulationIsActive() && g_GameManager.isNewGame &&
            g_GameManager.gameMode != CGameManager::MULTIPLAYER &&
            g_GameManager.gameMode != CGameManager::TUTORIAL) {
            CCountry *country = g_GameManager.GetCurCountry();
            if (country && !country->ai) {
                const int areaId = country->GetHighestValueArea();
                if (areaId >= 0 && !IsAreaFogged(BuildFogOfWarFrame(&g_Scene), areaId))
                    g_Scene.MoveCameraToArea(areaId);
            }
        }
        PrepareMapFlagRegions(&g_Scene);
        preparingMap = !SimulationIsActive();
        this->waitedAfterGameInited = 0;
        this->gameInited = !preparingMap;
        return true;
    } else if ( event.info.gui.type== Event::Info::GUIInfo::FADE_OUT){
        if (preparingMode || preparingMap || !this->gameInited) return true;
        CStateManager::Instance()->SetCurState(GAME);

        return true;

    }
    return false;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"jmethodID spectatorResultMethod=nullptr;
std::atomic<bool> spectatorExit{false};
"############], after: r############"jmethodID spectatorResultMethod=nullptr;
jmethodID modeEntryMethod=nullptr,modeResetMethod=nullptr;
unsigned long long modeEntryTicket=0;
std::atomic<int> modeEntryChoice{0};
std::atomic<bool> spectatorExit{false};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"    spectatorResultMethod=env->GetStaticMethodID(cls,"showSpectatorResult","()V");
    fallbackMethod=env->GetStaticMethodID(cls,"pauseBattle","(Z)V");
"############], after: r############"    spectatorResultMethod=env->GetStaticMethodID(cls,"showSpectatorResult","()V");
    modeEntryMethod=env->GetStaticMethodID(cls,"showGameplayMode","(J)V");
    modeResetMethod=env->GetStaticMethodID(cls,"resetGameplayMode","()V");
    fallbackMethod=env->GetStaticMethodID(cls,"pauseBattle","(Z)V");
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"bool ConsumeGameplaySpectatorExit(){return spectatorExit.exchange(false);}
bool PrepareLlmBattleEntry(){
"############], after: r############"bool ConsumeGameplaySpectatorExit(){return spectatorExit.exchange(false);}
extern "C" JNIEXPORT void JNICALL Java_com_easytech_wc2_LlmCommander_nativeGameplayMode(JNIEnv*,jclass,jlong ticket,jint choice){
    std::lock_guard<std::mutex> lock(entryMutex);
    if(static_cast<unsigned long long>(ticket)==modeEntryTicket&&modeEntryChoice==1
        &&(choice==2||choice==3||choice==-1))modeEntryChoice=choice;
}
void ResetGameplayModeEntry(){
    {std::lock_guard<std::mutex> lock(entryMutex);++modeEntryTicket;modeEntryChoice=0;}
    Call(modeResetMethod);
}
bool IsGameplaySpectatorSelected(){return modeEntryChoice==3;}
int PrepareGameplayModeEntry(){
    if(modeEntryChoice>=2)return 1;
    if(modeEntryChoice==-1)return -1;
    if(modeEntryChoice==1)return 0;
    if(!g_GameManager.isNewGame||SimulationIsActive()||g_GameManager.gameMode==CGameManager::MULTIPLAYER
        ||!GameplaySpectatorForScenario(g_GameManager.battleFileName)){modeEntryChoice=2;return 1;}
    unsigned long long ticket;
    {std::lock_guard<std::mutex> lock(entryMutex);ticket=++modeEntryTicket;modeEntryChoice=1;}
    Env e;
    if(!e.env||!bridge||!modeEntryMethod){modeEntryChoice=-1;return -1;}
    e.env->CallStaticVoidMethod(bridge,modeEntryMethod,static_cast<jlong>(ticket));
    if(e.env->ExceptionCheck()){e.env->ExceptionClear();modeEntryChoice=-1;WriteNativeLog("Spectator","entry mode dialog unavailable");return -1;}
    return 0;
}
bool PrepareLlmBattleEntry(){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp", before: &[r############"    const bool spectator = this->isNewGame && !SimulationIsActive()
        && this->gameMode != MULTIPLAYER && GameplaySpectatorForScenario(this->battleFileName);
    if (!IsRestoringMapVersion()) ClearMapVersionContext();
"############], after: r############"    const bool spectator = this->isNewGame && !SimulationIsActive()
        && this->gameMode != MULTIPLAYER && IsGameplaySpectatorSelected()
        && GameplaySpectatorForScenario(this->battleFileName);
    if (!IsRestoringMapVersion()) ClearMapVersionContext();
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r############"    private static LlmBattleDialog battleDialog;
    private static long entryTicket;
"############], after: r############"    private static LlmBattleDialog battleDialog;
    private static LlmBattleDialog modeDialog;
    private static long modeTicket;
    private static native void nativeGameplayMode(long ticket, int choice);
    private static long entryTicket;
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r############"        if (host.get() != activity) return;
        configEpoch++;
"############], after: r############"        if (host.get() != activity) return;
        if (modeTicket != 0) nativeGameplayMode(modeTicket, -1);
        resetGameplayMode();
        configEpoch++;
"############ },
    SourcePatch { path: "app/src/main/java/com/easytech/wc2/LlmCommander.java", before: &[r############"        prepareBattle(ticket, resumeSaved, false);
    }
"############], after: r############"        prepareBattle(ticket, resumeSaved, false);
    }
    public static synchronized void resetGameplayMode() {
        modeTicket = 0;
        final LlmBattleDialog dialog = modeDialog;
        modeDialog = null;
        final Activity activity = host.get();
        if (dialog != null && activity != null) activity.runOnUiThread(dialog::dismiss);
    }
    private static synchronized void finishGameplayMode(long ticket, int choice) {
        if (modeTicket != ticket) return;
        resetGameplayMode();
        nativeGameplayMode(ticket, choice);
    }
    public static synchronized void showGameplayMode(long ticket) {
        resetGameplayMode();
        final Activity activity = host.get();
        if (activity == null || activity.isFinishing()) { nativeGameplayMode(ticket, -1); return; }
        modeTicket = ticket;
        activity.runOnUiThread(() -> {
            synchronized (LlmCommander.class) {
                if (modeTicket != ticket) return;
                if (host.get() != activity || activity.isFinishing()) { finishGameplayMode(ticket, -1); return; }
                modeDialog = new LlmBattleDialog(activity);
                modeDialog.show();
                modeDialog.present("选择进入方式", "正常模式：操控所选国家，按原有规则进行对局。\n\n看海模式：所有国家由 AI 指挥，由你点击下一回合推进；可以拖动和缩放地图查看战况，不能移动部队或使用卡牌。",
                        "正常模式", () -> finishGameplayMode(ticket, 2),
                        "看海模式", () -> finishGameplayMode(ticket, 3));
            }
        });
    }
"############ },
];
