use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp", before: &[r############"#include "../MapStreaming.h"
#include "../NativeLog.h"
#include "../UnitMaintenance.h"
#include "../../simulation/SimulationRuntime.h"
"############], after: r############"#include "../MapStreaming.h"
#include "../NativeLog.h"
#include "../GameplayRules.h"
#include "../UnitMaintenance.h"
#include "../../simulation/SimulationRuntime.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp", before: &[r############"
void CGameManager::LoadBattle(const char *FileName) {
    if (!IsRestoringMapVersion()) ClearMapVersionContext();
    WorldWrap::SetEnabled(false);
"############], after: r############"
void CGameManager::LoadBattle(const char *FileName) {
    const bool spectator = this->isNewGame && !SimulationIsActive()
        && this->gameMode != MULTIPLAYER && GameplaySpectatorForScenario(this->battleFileName);
    if (!IsRestoringMapVersion()) ClearMapVersionContext();
    WorldWrap::SetEnabled(false);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp", before: &[r############"                        }
                        const char *Commander = CountryElement->Attribute("commander");
                        country->SetCommander(
                                Commander != nullptr && Commander[0] != '\0' ? Commander : "common3");
"############], after: r############"                        }
                        const char *Commander = CountryElement->Attribute("commander");
                        if (spectator) country->ai = true;
                        country->SetCommander(
                                Commander != nullptr && Commander[0] != '\0' ? Commander : "common3");
"############ },
];
