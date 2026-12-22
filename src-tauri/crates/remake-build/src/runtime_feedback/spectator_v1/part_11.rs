use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp", before: &[r############"    }
    CCountry *country = this->GetCurCountry();
    if (country == nullptr || country->ai || this->AIAction || this->SkipMode) {
        return false;
    }
"############], after: r############"    }
    CCountry *country = this->GetCurCountry();
    if (country == nullptr || (!IsGameplaySpectator() && (country->ai || this->AIAction)) || this->SkipMode) {
        return false;
    }
"############ },
];
