use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/LlmIntelligence.cpp",
        before: &[r#####"#include "LlmIntelligence.h"
#include "GameplayRulesInternal.h"
"#####],
        after: r#####"#include "LlmIntelligence.h"
#include "CardAvailability.h"
#include "GameplayRulesInternal.h"
"#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/LlmObservation.cpp",
        before: &[r#####"    out<<"{\"protocol\":4,\"session\":"<<J(std::to_string(battleEpoch)+":"+country->id)<<",\"stateRevision\":"<<J(revision.str())
"#####],
        after: r#####"    std::ostringstream session;session<<battleEpoch<<':'<<country->id;
    out<<"{\"protocol\":4,\"session\":"<<J(session.str())<<",\"stateRevision\":"<<J(revision.str())
"#####,
    },
];

pub(super) const ORDER_RECEIPTS: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/LlmCommander.cpp",
        before: &[r#####"    turn.completed[key]={OrderSignature(order),status,success};turn.dependencyResults[order.actionId]=success;
"#####],
        after: r#####"    auto &completed=turn.completed[key];completed.signature=OrderSignature(order);completed.status=status;completed.success=success;
    turn.dependencyResults[order.actionId]=success;
"#####,
    },
];
