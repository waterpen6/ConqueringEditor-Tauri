use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"            || (this->guiWarning && (this->guiWarning->flags & (GUIElement::SHOWN)))
            || (!g_autoPlayDelegated && this->guiDialogue && (this->guiDialogue->flags & (GUIElement::SHOWN))))
"############], after: r############"            || (this->guiWarning && (this->guiWarning->flags & (GUIElement::SHOWN)))
            || (IsGameplaySpectator() && this->guiBuyCard && (this->guiBuyCard->flags & GUIElement::SHOWN))
            || (!g_autoPlayDelegated && this->guiDialogue && (this->guiDialogue->flags & (GUIElement::SHOWN))))
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"            }
        } else {
            if (g_GameManager.SkipMode)
"############], after: r############"            }
        }
        if (!g_GameManager.IsManipulate()) {
            if (g_GameManager.SkipMode)
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"            CActionAI::Instance()->InitAI();
        }
"############], after: r############"            CActionAI::Instance()->InitAI();
        } else if (!IsGameplaySpectatorWaiting() && !IsGameplayModalOpen()
                   && !g_GameManager.result && g_GameManager.AIAction) {
            StopGameSE();
            g_GameManager.SkipMode = true;
        }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    }
    if (g_GameManager.IsManipulate()) {
        this->ResetTouchState();
"############], after: r############"    }
    if (g_GameManager.IsManipulate() || (IsGameplaySpectator() && !IsGameplayModalOpen())) {
        this->ResetTouchState();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    if (this->guiBuyCard->buttonOk == event->info.gui.ptr){
        CardDef *selectedCard = this->guiBuyCard->GetSelCard();
"############], after: r############"    if (this->guiBuyCard->buttonOk == event->info.gui.ptr){
        if (IsGameplaySpectator()) return true;
        CardDef *selectedCard = this->guiBuyCard->GetSelCard();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"void CGameState::setPlayerUseCardAction() {
    if (this->guiBuyCard == nullptr || this->guiSelArmy == nullptr ||
"############], after: r############"void CGameState::setPlayerUseCardAction() {
    if (IsGameplaySpectator()) return;
    if (this->guiBuyCard == nullptr || this->guiSelArmy == nullptr ||
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"    auto selected=g_Scene.GetSelectedArea();
    std::string details=GameplayCardDescription(g_GameManager.GetPlayerCountry(),buyCard->GetSelCard(),selected?selected->id:-1);
    const auto selectedCard=buyCard->GetSelCard();
"############], after: r############"    auto selected=g_Scene.GetSelectedArea();
    std::string details=GameplayCardDescription(IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry(),buyCard->GetSelCard(),selected?selected->id:-1);
    const auto selectedCard=buyCard->GetSelCard();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"static CCountry *GetVisibleCardCountry() {
    CCountry *country = g_GameManager.GetPlayerCountry();
"############], after: r############"static CCountry *GetVisibleCardCountry() {
    if (IsGameplaySpectator()) return GameplaySpectatorCountry();
    CCountry *country = g_GameManager.GetPlayerCountry();
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"    if (buyCard == nullptr || (buyCard->flags & 0x20000) == 0 || !IsCustomCardImage(card) ||
        !GameplayCardDescription(g_GameManager.GetPlayerCountry(),card,-1).empty()) {
        if (g_customIntroTuneOverlayVisible) {
"############], after: r############"    if (buyCard == nullptr || (buyCard->flags & 0x20000) == 0 || !IsCustomCardImage(card) ||
        !GameplayCardDescription(IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry(),card,-1).empty()) {
        if (g_customIntroTuneOverlayVisible) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"
void GUIBuyCard::ResetCardState() {

    CCountry *Country = g_GameManager.GetPlayerCountry();

"############], after: r############"
extern "C" CardDef *easytech_ZN10GUIBuyCard10GetSelCardEv(GUIBuyCard *);
extern "C" bool easytech_ZN10GUIBuyCard13CanBuySelCardEv(GUIBuyCard *);

CardDef *GUIBuyCard::GetSelCard() {
    if (!IsGameplaySpectator()) return easytech_ZN10GUIBuyCard10GetSelCardEv(this);
    auto country=GameplaySpectatorCountry();
    return this->selCardId<0 || !country ? nullptr
        : CObjectDef::Instance()->GetCardDef(static_cast<CARD_ID>(this->selCardId),country);
}

bool GUIBuyCard::CanBuySelCard() {
    // The native confirm handler also executes cards directly, before CGameState sees the event.
    return !IsGameplaySpectator() && easytech_ZN10GUIBuyCard13CanBuySelCardEv(this);
}

void GUIBuyCard::ResetCardState() {

    CCountry *Country = IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry();

"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"
    if (Country->ai){
        return;
"############], after: r############"
    if (Country->ai && !IsGameplaySpectator()){
        return;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"    if (!ShowCustomCardIntroImage(this, selectedCard)) {
        this->SetSelCardIntro();
    }
"############], after: r############"    if (!ShowCustomCardIntroImage(this, selectedCard)) {
        if (IsGameplaySpectator()) {
            if (selectedCard) {
                this->nameText.SetText(g_LocalizableStrings.GetString(selectedCard->name.c_str()));
                this->introText.SetText(g_LocalizableStrings.GetString(selectedCard->intro.c_str()));
            }
        } else this->SetSelCardIntro();
    }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"    ecGraphics::Instance()->RenderRect(titleRect.x, titleRect.y, titleRect.w, titleRect.h, 0xff2d3365u);
    CCountry *country = g_GameManager.GetPlayerCountry();
    ArmyDef *army = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,
"############], after: r############"    ecGraphics::Instance()->RenderRect(titleRect.x, titleRect.y, titleRect.w, titleRect.h, 0xff2d3365u);
    CCountry *country = IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry();
    ArmyDef *army = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"void GUIBuyCard::OnRender() {
    if (GetCardUiConfig().customized && !GetCardUiElement(CARD_UI_CARD_LIST).visible)
"############], after: r############"void GUIBuyCard::OnRender() {
    if (auto country=GameplaySpectatorCountry()) {
        if (this->goldGui) {
            this->goldGui->SetMoney(country->money);
            this->goldGui->SetIndustry(country->industry);
        }
        if (this->techGui) this->techGui->technology=country->tech;
    }
    if (GetCardUiConfig().customized && !GetCardUiElement(CARD_UI_CARD_LIST).visible)
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GUICardRelated.cpp", before: &[r############"        this->textMovement.SetColor(0xFF4BA8E4);
        if (g_GameManager.GetPlayerCountry() && !g_GameManager.GetPlayerCountry()->ai) {
            ArmyDef *tmp_army_def = CObjectDef::Instance()->GetArmyDef(this->cardDef->relatedArmyId, g_GameManager.GetPlayerCountry()->name);
            if (tmp_army_def != nullptr) {
"############], after: r############"        this->textMovement.SetColor(0xFF4BA8E4);
        CCountry *cardCountry=IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry();
        if (cardCountry && (IsGameplaySpectator() || !cardCountry->ai)) {
            ArmyDef *tmp_army_def = CObjectDef::Instance()->GetArmyDef(this->cardDef->relatedArmyId, cardCountry->name);
            if (tmp_army_def != nullptr) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayHud.cpp", before: &[r############"    }
    if(!country)country=g_GameManager.GetPlayerCountry();
    found->second->Refresh(bounds,id,country,card,color);return true;
"############], after: r############"    }
    if(!country)country=IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry();
    found->second->Refresh(bounds,id,country,card,color);return true;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayHud.cpp", before: &[r############"bool DrawGameplayCardCosts(GUIElement *owner,const CardDef *card,const GUIRect &bounds,unsigned int color,ecImage *paper){
    auto country=g_GameManager.GetPlayerCountry();if(!country||!card)return false;
    auto area=g_Scene.GetSelectedArea();const int areaId=area?area->id:-1;
"############], after: r############"bool DrawGameplayCardCosts(GUIElement *owner,const CardDef *card,const GUIRect &bounds,unsigned int color,ecImage *paper){
    auto country=IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry();if(!country||!card)return false;
    auto area=g_Scene.GetSelectedArea();const int areaId=area?area->id:-1;
"############ },
];
