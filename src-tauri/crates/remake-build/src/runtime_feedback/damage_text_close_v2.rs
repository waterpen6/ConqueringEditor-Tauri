use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"    BattleTextAnchor anchor{x - 30 * scale, x + 34 * scale, modelY - 12 * scale};"####],
        after: r####"    BattleTextAnchor anchor{x, x, modelY};"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"            anchor.left = std::min(anchor.left, std::min(x0, x1));
            anchor.right = std::max(anchor.right, std::max(x0, x1));
            anchor.top = std::min(anchor.top, modelY - rect.refy * scale);"####],
        after: r####"            anchor.left = std::min(x0, x1);
            anchor.right = std::max(x0, x1);
            anchor.top = modelY - rect.refy * scale;"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/fights/FightLogics.cpp",
        before: &[r####"    const float x = left ? anchor.left - halfWidth - 3.0f : anchor.right + halfWidth + 3.0f;
    g_FightTextMgr.AddText(x, anchor.top - measure.GetHeight() - 3.0f, text, 0xFF0000FF);"####],
        after: r####"    const float x = left ? anchor.left - halfWidth : anchor.right + halfWidth;
    g_FightTextMgr.AddText(x, anchor.top - measure.GetHeight() * 0.5f, text, 0xFF0000FF);"####,
    },
];
