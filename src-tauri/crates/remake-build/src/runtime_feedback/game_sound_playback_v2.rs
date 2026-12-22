use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech.h",
        before: &[r####"static inline void PlayGameSE(enum SND_EFFECT) {
    return;
}

static inline void StopGameSE() {
    return;
}"####],
        after: r####"static inline void PlayGameSE(enum SND_EFFECT effect) {
    g_SoundRes.PlayCharSE(effect);
}

static inline void StopGameSE() {
    // Playback may already be muted when entering an AI or skipped turn.
    CCSoundBox *sound = CCSoundBox::GetInstance();
    if (sound != nullptr) sound->StopAllSE();
}"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameTurnBegin.cpp",
        before: &[r####"    } else {

        if (game != nullptr) {
            game->HideAIProgress();
        }
        if (this->gameMode != CGameManager::TUTORIAL) {
            if (game != nullptr) {
                game->PlayerCountryBegin();
            }
        }
        this->SkipMode = false;

        int areaId = pCountry->GetHighestValueArea();"####],
        after: r####"    } else {
        // Clear the previous turn's fast-forward mute before showing player UI.
        this->SkipMode = false;
        if (game != nullptr) {
            game->HideAIProgress();
        }
        if (this->gameMode != CGameManager::TUTORIAL) {
            if (game != nullptr) {
                game->PlayerCountryBegin();
            }
        }
        int areaId = pCountry->GetHighestValueArea();"####,
    },
];
