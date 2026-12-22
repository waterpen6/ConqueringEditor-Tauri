use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/GUI_2.cpp",
        before: &[r####"    if (upkeep <= 0 || !GetMainHudElement(id).visible || IsMainHudElementCustomized(id)
        || IsMainHudElementCustomized(MAIN_HUD_ROUND_POPUP_BOARD)) return;
    const GUIRect number = RoundPopupAbsoluteRect(owner, id);"####],
        after: r####"    if (!GetMainHudElement(id).visible) return;
    const GUIRect number = RoundPopupAbsoluteRect(owner, id);"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GUI_2.cpp",
        before: &[r####"    const GUIRect board = RoundPopupAbsoluteRect(owner, MAIN_HUD_ROUND_POPUP_BOARD);
    const float width = std::max(1.0f, board.x + board.w - 20.0f - number.x);
    text.SetParagraphSize(6.0f);
    text.Render({number.x, number.y + number.h - 4.0f, width, 7.0f}, 0xff3d3007u);"####],
        after: r####"    const float scale = number.h / 19.0f;
    const float width = std::max(number.w, 96.0f * scale);
    text.SetParagraphSize(6.0f * scale);
    text.Render({number.x, number.y + number.h - 4.0f * scale, width, 7.0f * scale}, 0xff3d3007u);"####,
    },
];
