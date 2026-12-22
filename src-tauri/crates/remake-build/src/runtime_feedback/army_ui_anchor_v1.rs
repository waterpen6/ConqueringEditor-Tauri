use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/CGameRes.cpp",
        before: &[r####"void CGameRes::RenderUIArmyByDef(const char *CountryName, float x, float y, ArmyDef *armyDef, bool sea, int HP,
                                 int MaxHP, int Movement, int Cards, int Level) {
    ecImage *ArmyImage = this->GetArmyImageByDef(CountryName, armyDef, sea);
    if (ArmyImage != nullptr) {
        ArmyImage->SetColor(0xFFFFFFFF, -1);
        ArmyImage->RenderEx(x, y, 0.0, -1.0, 1.0);"####],
        after: r####"void CGameRes::RenderUIArmyByDef(const char *CountryName, float x, float y, ArmyDef *armyDef, bool sea, int HP,
                                 int MaxHP, int Movement, int Cards, int Level) {
    ecImage *ArmyImage = this->GetArmyImageByDef(CountryName, armyDef, sea);
    if (ArmyImage != nullptr) {
        ArmyImage->SetColor(0xFFFFFFFF, -1);
        const auto &frame = ArmyImage->textureRect;
        ArmyImage->RenderEx(x + frame.w * 0.5f - frame.refx,
                           y - 12.0f - frame.h + frame.refy, 0.0f, -1.0f, 1.0f);"####,
    },
];
