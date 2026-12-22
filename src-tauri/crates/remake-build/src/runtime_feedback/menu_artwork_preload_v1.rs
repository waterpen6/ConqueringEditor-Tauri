use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ConquestPaging.cpp",
        before: &[r######"        return nullptr;
    }
    button->SetVisible(false);
    menu->AddChild(button, true);
    return button;
}

}

void GUIMainMenu::Init(const GUIRect &rect) {
    easytech_ZN11GUIMainMenu4InitERK7GUIRect(this, rect);
    ApplyMainMenuLayout(this);
    g_pagingStates.erase(this);
    ConquestPagingState &state = g_pagingStates[this];
    std::fill(
        state.currentPhysicalIndices,
        state.currentPhysicalIndices + kConquestsPerPage,
        -1
    );
    std::fill(
        state.previewPhysicalIndices,
        state.previewPhysicalIndices + kConquestsPerPage,
        -1
    );
    state.totalConquests = CountConquests();
    if (state.totalConquests <= 0) state.totalConquests = kConquestsPerPage;

    GUIElement::s_TextureRes.LoadRes("selbattle_hd.xml", true);
    GUIElement::s_TextureRes.LoadRes("image_newgame_hd.xml", true);
    CaptureBaseRects(this, state);
    CreatePreviewLayer(this, state);
    CreatePreviewButtons(state);
    CreateCardOverlays(this, state);
    CreatePaperOverlay(this);
    state.arrowLeft = CreateArrowButton(
        this, "new_game_left_bg.png", "new_game_left_bg.png", "buttontext_back.png"
    );
    state.arrowRight = CreateArrowButton(
        this, "new_game_right_bg.png", "new_game_right_bg.png", "buttontext_next.png"
"######],
        after: r######"        return nullptr;
    }
    button->SetVisible(false);
    menu->AddChild(button, true);
    return button;
}

}

void GUIMainMenu::Init(const GUIRect &rect) {
    // Native menu construction captures these sprites, so later loading cannot repair its images.
    GUIElement::s_TextureRes.LoadRes("selbattle_hd.xml", true);
    GUIElement::s_TextureRes.LoadRes("image_newgame_hd.xml", true);
    easytech_ZN11GUIMainMenu4InitERK7GUIRect(this, rect);
    ApplyMainMenuLayout(this);
    g_pagingStates.erase(this);
    ConquestPagingState &state = g_pagingStates[this];
    std::fill(
        state.currentPhysicalIndices,
        state.currentPhysicalIndices + kConquestsPerPage,
        -1
    );
    std::fill(
        state.previewPhysicalIndices,
        state.previewPhysicalIndices + kConquestsPerPage,
        -1
    );
    state.totalConquests = CountConquests();
    if (state.totalConquests <= 0) state.totalConquests = kConquestsPerPage;

    CaptureBaseRects(this, state);
    CreatePreviewLayer(this, state);
    CreatePreviewButtons(state);
    CreateCardOverlays(this, state);
    CreatePaperOverlay(this);
    state.arrowLeft = CreateArrowButton(
        this, "new_game_left_bg.png", "new_game_left_bg.png", "buttontext_back.png"
    );
    state.arrowRight = CreateArrowButton(
        this, "new_game_right_bg.png", "new_game_right_bg.png", "buttontext_next.png"
"######,
    },
];
