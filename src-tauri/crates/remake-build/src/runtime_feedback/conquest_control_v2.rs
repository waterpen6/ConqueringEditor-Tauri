use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameBattleStartEnd.cpp",
        before: &[r####"        if (country == nullptr || country->ai || country->defeated) continue;
        if (firstPlayer == this->allCountry.end()) firstPlayer = it;"####],
        after: r####"        if (country == nullptr || country->ai || country->defeated) continue;
        if (this->gameMode == CONQUEST && country->IsConquested()) continue;
        if (firstPlayer == this->allCountry.end()) firstPlayer = it;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GameplayRules.cpp",
        before: &[r####"    Gameplay::preparedPlayer.clear();if(!manager)return;auto player=manager->GetPlayerCountry();"####],
        after: r####"    Gameplay::preparedPlayer.clear();if(!manager)return;auto player=GameplayObjectivePlayer(manager);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GameplayRules.cpp",
        before: &[r####"CCountry *GameplayObjectivePlayer(CGameManager *manager){
    if(!manager)return nullptr;if(!Gameplay::runtime.player.empty())for(auto c:manager->allCountry)if(c&&Gameplay::runtime.player==c->id)return c;
    return manager->GetPlayerCountry();
}"####],
        after: r####"CCountry *GameplayObjectivePlayer(CGameManager *manager){
    if(!manager)return nullptr;
    CCountry *player=nullptr;
    if(!Gameplay::runtime.player.empty())for(auto country:manager->allCountry)
        if(country&&Gameplay::runtime.player==country->id){player=country;break;}
    if(!player)player=manager->GetPlayerCountry();
    if(manager->gameMode!=CGameManager::CONQUEST||SimulationIsActive())return player;
    const auto survives=[](CCountry *country){
        return country&&!country->ai&&!country->defeated&&!country->IsConquested();
    };
    if(survives(player))return player;
    for(auto country:manager->allCountry)if(survives(country))return country;
    return nullptr;
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r####"        if (!SimulationIsActive()) return;
    }

    if (Country->ai) {"####],
        after: r####"        if (!SimulationIsActive()) return;
    }

    if (this->gameMode == CONQUEST && !SimulationIsActive() && Country->defeated) {
        if (this->CheckAndSetResult()) {
            if (GameState != nullptr) {
                char notice[48];
                GameState->spawnGUIVictory(notice);
            }
        } else {
            WriteNativeLog("Turn", "advance defeated player country=%s", Country->id);
            this->EndTurn();
        }
        return;
    }

    if (Country->ai) {"####,
    },
];
