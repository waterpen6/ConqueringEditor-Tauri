use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Execution.cpp", before: &[r############"#include "../AndroidOverlayBridge.h"
#include "../NativeLog.h"
#include <algorithm>
#include <cstdio>
"############], after: r############"#include "../AndroidOverlayBridge.h"
#include "../NativeLog.h"
#include "../GameplayRules.h"
#include <algorithm>
#include <cstdio>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Execution.cpp", before: &[r############"
bool ResolvePendingConquestScenarioChoicesForSimulation() {
    if (!SimulationIsActive() || !IsScenarioEventsActive()) {
        return true;
    }
"############], after: r############"
bool ResolvePendingConquestScenarioChoicesForSimulation() {
    if ((!SimulationIsActive() && !IsGameplaySpectator()) || !IsScenarioEventsActive()) {
        return true;
    }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Execution.cpp", before: &[r############"            }
            const ScenarioEventDefinition &definition = g_configuredEventDefinitions[index];
            int preferredChoice = SimulationChooseEventChoice(
                    g_configuredEvents[index].id.c_str(), definition.choiceCount);
            if (preferredChoice < 0 || preferredChoice >= definition.choiceCount) {
                preferredChoice = 0;
"############], after: r############"            }
            const ScenarioEventDefinition &definition = g_configuredEventDefinitions[index];
            int preferredChoice = SimulationIsActive() ? SimulationChooseEventChoice(
                    g_configuredEvents[index].id.c_str(), definition.choiceCount) : 0;
            if (preferredChoice < 0 || preferredChoice >= definition.choiceCount) {
                preferredChoice = 0;
"############ },
];
