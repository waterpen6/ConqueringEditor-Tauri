use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/SoundMuteOverrides.cpp",
        before: &[r####"extern "C" void _ZN9CSoundRes10PlayCharSEE10SND_EFFECT(CSoundRes *, SND_EFFECT) {
}

extern "C" void _ZN10CCSoundBox6PlaySEEPKc(CCSoundBox *, const char *) {
}

extern "C" void _ZN10CCSoundBox6LoadSEEPKc(CCSoundBox *, const char *) {
}

extern "C" void _ZN10CCSoundBox9StopAllSEEv(CCSoundBox *) {
}"####],
        after: r####"extern "C" void easytech_ZN9CSoundRes10PlayCharSEE10SND_EFFECT(CSoundRes *, SND_EFFECT);
extern "C" void easytech_ZN10CCSoundBox6PlaySEEPKc(CCSoundBox *, const char *);
extern "C" void easytech_ZN10CCSoundBox6LoadSEEPKc(CCSoundBox *, const char *);
extern "C" void easytech_ZN10CCSoundBox9StopAllSEEv(CCSoundBox *);

extern "C" void _ZN9CSoundRes10PlayCharSEE10SND_EFFECT(CSoundRes *self, SND_EFFECT effect) {
    easytech_ZN9CSoundRes10PlayCharSEE10SND_EFFECT(self, effect);
}

extern "C" void _ZN10CCSoundBox6PlaySEEPKc(CCSoundBox *self, const char *name) {
    easytech_ZN10CCSoundBox6PlaySEEPKc(self, name);
}

extern "C" void _ZN10CCSoundBox6LoadSEEPKc(CCSoundBox *self, const char *name) {
    easytech_ZN10CCSoundBox6LoadSEEPKc(self, name);
}

extern "C" void _ZN10CCSoundBox9StopAllSEEv(CCSoundBox *self) {
    easytech_ZN10CCSoundBox9StopAllSEEv(self);
}"####,
    },
];
