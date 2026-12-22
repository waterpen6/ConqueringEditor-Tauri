use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/GameplayVictory.cpp", before: &[r############"
bool InitializeGoals(CGameManager *manager,bool loaded){
    const Scenario *s=CurrentScenario();if(!s)return true;CCountry *player=GameplayObjectivePlayer(manager);
    const auto armies=!loaded&&(HasArmyGoals(s->victory)||HasArmyGoals(s->great))?LivingArmyIds():std::set<std::string>{};
"############], after: r############"
bool InitializeGoals(CGameManager *manager,bool loaded){
    if(IsGameplaySpectator())return true;
    const Scenario *s=CurrentScenario();if(!s)return true;CCountry *player=GameplayObjectivePlayer(manager);
    const auto armies=!loaded&&(HasArmyGoals(s->victory)||HasArmyGoals(s->great))?LivingArmyIds():std::set<std::string>{};
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayVictory.cpp", before: &[r############"}

bool HasGameplayVictoryRules(){const auto s=Gameplay::CurrentScenario();return Gameplay::runtime.initialized&&s&&s->victory.active;}
void GameplayRoundCompleted(int round){Gameplay::runtime.completedRounds=std::max(Gameplay::runtime.completedRounds,round);}
void GameplayTerritoryChanged(int id){
"############], after: r############"}

bool GameplaySpectatorForScenario(const char *file){
    Gameplay::Config next;
    if(!Gameplay::ReadConfig(next))return false;
    auto scenario=next.scenarios.find(file?file:"");
    return scenario!=next.scenarios.end()&&scenario->second.spectator;
}
bool IsGameplaySpectator(){
    const auto s=Gameplay::CurrentScenario();
    return Gameplay::runtime.initialized&&s&&s->spectator;
}
bool IsGameplaySpectatorFinished(CGameManager *manager){
    if(!manager||!IsGameplaySpectator())return false;
    std::vector<CCountry*> survivors;
    for(auto country:manager->allCountry){
        if(!country||country->defeated||country->alliance==NEUTRAL||country->alliance==NO_BELONGING||country->IsConquested())continue;
        for(auto other:survivors)if(!AreDiplomaticAllies(country,other))return false;
        survivors.push_back(country);
    }
    return true;
}
bool HasGameplayVictoryRules(){const auto s=Gameplay::CurrentScenario();return Gameplay::runtime.initialized&&s&&!s->spectator&&s->victory.active;}
void GameplayRoundCompleted(int round){Gameplay::runtime.completedRounds=std::max(Gameplay::runtime.completedRounds,round);}
void GameplayTerritoryChanged(int id){
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayVictory.cpp", before: &[r############"}
int EvaluateGameplayVictory(CGameManager *manager,bool great){
    using namespace Gameplay;if(!manager||!runtime.initialized||!runtime.valid)return -1;auto s=CurrentScenario();if(!s)return 0;const Group &g=great?s->great:s->victory;if(!g.active)return 0;
    const int turn=manager->currentTurnNumMinusOne+1;auto player=GameplayObjectivePlayer(manager);if(!player||player->IsConquested())return -1;
"############], after: r############"}
int EvaluateGameplayVictory(CGameManager *manager,bool great){
    if(IsGameplaySpectator())return 0;
    using namespace Gameplay;if(!manager||!runtime.initialized||!runtime.valid)return -1;auto s=CurrentScenario();if(!s)return 0;const Group &g=great?s->great:s->victory;if(!g.active)return 0;
    const int turn=manager->currentTurnNumMinusOne+1;auto player=GameplayObjectivePlayer(manager);if(!player||player->IsConquested())return -1;
"############ },
];
