use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Actions.cpp", before: &[r############"#include "World.h"
#include "../NativeLog.h"
#include <algorithm>
#include <climits>
"############], after: r############"#include "World.h"
#include "../NativeLog.h"
#include "../GameplayRules.h"
#include <algorithm>
#include <climits>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Actions.cpp", before: &[r############"            country->tech = ApplyEventIntegerOperation(country->tech, action, 0, INT_MAX);
        } else if (action->property == "ai") {
            country->ai = action->propertyValue != 0;
        } else if (action->property == "commanderTurn") {
            country->commanderTurn = ApplyEventIntegerOperation(country->commanderTurn, action, 0,
"############], after: r############"            country->tech = ApplyEventIntegerOperation(country->tech, action, 0, INT_MAX);
        } else if (action->property == "ai") {
            country->ai = IsGameplaySpectator() || action->propertyValue != 0;
        } else if (action->property == "commanderTurn") {
            country->commanderTurn = ApplyEventIntegerOperation(country->commanderTurn, action, 0,
"############ },
];
