use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Notices.cpp", before: &[r############"#include "Incidents.h"
#include "../AndroidOverlayBridge.h"
#include <algorithm>
#include <cstdio>
"############], after: r############"#include "Incidents.h"
#include "../AndroidOverlayBridge.h"
#include "../GameplayRules.h"
#include <algorithm>
#include <cstdio>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/scenario_events/Notices.cpp", before: &[r############"    }
    StopEventAudioInterruptedByNextEvent(storage->id);
    if (!storage->noticeEnabled) {
        return;
"############], after: r############"    }
    StopEventAudioInterruptedByNextEvent(storage->id);
    // Event effects and history still run; spectator turns must not wait for a human choice.
    if (IsGameplaySpectator()) return;
    if (!storage->noticeEnabled) {
        return;
"############ },
];
