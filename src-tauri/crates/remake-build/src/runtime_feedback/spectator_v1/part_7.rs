use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"jmethodID journalMethod=nullptr,showJournalMethod=nullptr;
jmethodID entryMethod=nullptr,fallbackMethod=nullptr;
jmethodID acceptedMethod=nullptr;
jmethodID refreshModelsMethod=nullptr,pickerMethod=nullptr,dismissPickerMethod=nullptr;
"############], after: r############"jmethodID journalMethod=nullptr,showJournalMethod=nullptr;
jmethodID entryMethod=nullptr,fallbackMethod=nullptr;
jmethodID spectatorResultMethod=nullptr;
std::atomic<bool> spectatorExit{false};
jmethodID acceptedMethod=nullptr;
jmethodID refreshModelsMethod=nullptr,pickerMethod=nullptr,dismissPickerMethod=nullptr;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"    journalMethod=env->GetStaticMethodID(cls,"receiveJournal","([BJ)V");
    showJournalMethod=env->GetStaticMethodID(cls,"showRoundDetails","()V");
    entryMethod=env->GetStaticMethodID(cls,"prepareBattle","(JZ)V");
    fallbackMethod=env->GetStaticMethodID(cls,"pauseBattle","(Z)V");
    acceptedMethod=env->GetStaticMethodID(cls,"commandsAccepted","()V");
"############], after: r############"    journalMethod=env->GetStaticMethodID(cls,"receiveJournal","([BJ)V");
    showJournalMethod=env->GetStaticMethodID(cls,"showRoundDetails","()V");
    entryMethod=env->GetStaticMethodID(cls,"prepareBattle","(JZZ)V");
    spectatorResultMethod=env->GetStaticMethodID(cls,"showSpectatorResult","()V");
    fallbackMethod=env->GetStaticMethodID(cls,"pauseBattle","(Z)V");
    acceptedMethod=env->GetStaticMethodID(cls,"commandsAccepted","()V");
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"extern "C" JNIEXPORT void JNICALL Java_com_easytech_wc2_LlmCommander_nativeBattleNotice(JNIEnv*,jclass,jboolean shown){battleNotice=shown;}
bool IsLlmBattleNoticeOpen(){return battleNotice;}
bool PrepareLlmBattleEntry(){
    if(battleChoice>=2){
"############], after: r############"extern "C" JNIEXPORT void JNICALL Java_com_easytech_wc2_LlmCommander_nativeBattleNotice(JNIEnv*,jclass,jboolean shown){battleNotice=shown;}
bool IsLlmBattleNoticeOpen(){return battleNotice;}
extern "C" JNIEXPORT void JNICALL Java_com_easytech_wc2_LlmCommander_nativeSpectatorExit(JNIEnv*,jclass){spectatorExit=true;}
bool ShowGameplaySpectatorResult(){return Call(spectatorResultMethod);}
bool ConsumeGameplaySpectatorExit(){return spectatorExit.exchange(false);}
bool PrepareLlmBattleEntry(){
    if(battleChoice>=2){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"    if(battleChoice==1)return false;
    const auto scenario=Gameplay::CurrentScenario();
    if(!scenario||!scenario->llm.enabled||SimulationIsActive()||g_GameManager.gameMode==CGameManager::MULTIPLAYER){battleChoice=2;return true;}
    const bool saved=!g_GameManager.isNewGame;
    const bool resume=saved&&Gameplay::runtime.llmControl!=0;
    if(saved)for(auto country:g_GameManager.allCountry)if(IsLlmCountryConfigured(country))resumeCountries.insert(country->id);
"############], after: r############"    if(battleChoice==1)return false;
    const auto scenario=Gameplay::CurrentScenario();
    if(!scenario||(!scenario->llm.enabled&&!IsGameplaySpectator())||SimulationIsActive()||g_GameManager.gameMode==CGameManager::MULTIPLAYER){battleChoice=2;return true;}
    const bool saved=!g_GameManager.isNewGame;
    if(saved&&Gameplay::runtime.llmControl==0){battleChoice=2;return true;}
    const bool resume=saved&&Gameplay::runtime.llmControl!=0;
    if(saved)for(auto country:g_GameManager.allCountry)if(IsLlmCountryConfigured(country))resumeCountries.insert(country->id);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"    Env e;
    if(!e.env||!bridge||!entryMethod){battleChoice=resume?4:2;WriteNativeLog("Llm","entry bridge unavailable; using local AI");return false;}
    e.env->CallStaticVoidMethod(bridge,entryMethod,static_cast<jlong>(ticket),resume?JNI_TRUE:JNI_FALSE);
    if(e.env->ExceptionCheck()){e.env->ExceptionClear();battleChoice=resume?4:2;WriteNativeLog("Llm","entry dialog failed; using local AI");}
    return false;
"############], after: r############"    Env e;
    if(!e.env||!bridge||!entryMethod){battleChoice=resume?4:2;WriteNativeLog("Llm","entry bridge unavailable; using local AI");return false;}
    e.env->CallStaticVoidMethod(bridge,entryMethod,static_cast<jlong>(ticket),resume?JNI_TRUE:JNI_FALSE,IsGameplaySpectator()?JNI_TRUE:JNI_FALSE);
    if(e.env->ExceptionCheck()){e.env->ExceptionClear();battleChoice=resume?4:2;WriteNativeLog("Llm","entry dialog failed; using local AI");}
    return false;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"bool IsLlmCountryConfigured(CCountry *country){
    const auto scenario=Gameplay::CurrentScenario();
    if(!country||!country->ai||!scenario||!scenario->llm.enabled)return false;
    if(!scenario->llm.alliesEnabled){
        for(int index=0;index<g_GameManager.GetNumCountries();++index){
"############], after: r############"bool IsLlmCountryConfigured(CCountry *country){
    const auto scenario=Gameplay::CurrentScenario();
    if(!country||!country->ai||!scenario)return false;
    if(IsGameplaySpectator())return true;
    if(!scenario->llm.enabled)return false;
    if(!scenario->llm.alliesEnabled){
        for(int index=0;index<g_GameManager.GetNumCountries();++index){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/LlmCommander.cpp", before: &[r############"bool IsLlmResuming(const std::string &country){return resumeCountries.count(country)!=0;}
void ResetLlmBattle(){
    prefetchedRound=prefetchedIndex=-1;
    battleNotice=false;
"############], after: r############"bool IsLlmResuming(const std::string &country){return resumeCountries.count(country)!=0;}
void ResetLlmBattle(){
    spectatorExit=false;
    prefetchedRound=prefetchedIndex=-1;
    battleNotice=false;
"############ },
];
