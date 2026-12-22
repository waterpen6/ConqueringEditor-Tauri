use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/GameplaySave.cpp", before: &[r############"    }
    config=std::move(stagedConfig);runtime=std::move(stagedRuntime);ClearStagedGameplaySave();++runtimeRevision;
    if(!ValidateRuntime(manager))return false;
    NormalizeBuildingOccupancy();return InstallBuildingCards()&&InitializeGoals(manager,true);
"############], after: r############"    }
    config=std::move(stagedConfig);runtime=std::move(stagedRuntime);ClearStagedGameplaySave();++runtimeRevision;
    if(IsGameplaySpectator()){
        if(!runtime.player.empty())return Fail("spectator save has a player");
        for(auto country:manager->allCountry)if(country&&!country->ai)return Fail("spectator save has human control");
    }
    if(!ValidateRuntime(manager))return false;
    NormalizeBuildingOccupancy();return InstallBuildingCards()&&InitializeGoals(manager,true);
"############ },
];
