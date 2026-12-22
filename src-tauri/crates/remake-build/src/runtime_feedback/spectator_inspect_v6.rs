use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"void CGameState::OnEnter() {

    SetChainActionMenuVisible(false);
    SetChainActionMenuOptions(GetFloatingOverlayOptionsMask());
"############], after: r############"void CGameState::OnEnter() {

    if (IsGameplaySpectator()) g_Scene.newRoundFlashing = false;
    SetChainActionMenuVisible(false);
    SetChainActionMenuOptions(GetFloatingOverlayOptionsMask());
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"            || (!g_autoPlayDelegated && this->guiDialogue && (this->guiDialogue->flags & (GUIElement::SHOWN))))
            break;
        if (g_GameManager.IsManipulate() || IsGameplaySpectator()) {
            float speed[2];
            this->touchInertia.Update(time);
"############], after: r############"            || (!g_autoPlayDelegated && this->guiDialogue && (this->guiDialogue->flags & (GUIElement::SHOWN))))
            break;
        if (g_GameManager.IsManipulate() || (IsGameplaySpectator() && skipFrameSteps == 0)) {
            float speed[2];
            this->touchInertia.Update(time);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"             && std::chrono::steady_clock::now() < skipDeadline);
    g_GameManager.AutoSaveCurrentGame();
    g_GameManager.DisplayAreaChange = false;
    ApplyMainHudVisibility(this);
"############], after: r############"             && std::chrono::steady_clock::now() < skipDeadline);
    g_GameManager.AutoSaveCurrentGame();
    if (IsGameplaySpectator()) {
        auto area=g_Scene.GetSelectedArea();
        const bool wasArmyShown=this->guiSelArmy && (this->guiSelArmy->flags & GUIElement::SHOWN);
        bool showArmy=false;
        if (area) {
            showArmy=area->armyCount>0 && IsMainHudElementVisible(MAIN_HUD_ARMY_SELECTOR);
            bool armiesChanged=false;
            if (this->guiSelArmy) {
                // AI can destroy or replace armies while the observer is inspecting this tile.
                armiesChanged=this->guiSelArmy->areaId!=area->id || this->guiSelArmy->armyCount!=area->armyCount;
                for (int i=0;i<4 && !armiesChanged;++i) {
                    auto item=this->guiSelArmy->armyItem[i];
                    if (item && item->army!=(i<area->armyCount?area->GetArmy(i):nullptr)) armiesChanged=true;
                }
                if (armiesChanged) this->guiSelArmy->SetArea(area->id);
            }
            if (this->guiTax && (armiesChanged || g_GameManager.DisplayAreaChange)) this->guiTax->SetArea(area->id);
        } else {
            if (this->guiTax) this->guiTax->Hide();
        }
        if (this->guiSelArmy && showArmy!=wasArmyShown) {
            this->guiSelArmy->SetVisible(showArmy);
            SyncArmySelectorOverlayState(showArmy);
        }
    }
    g_GameManager.DisplayAreaChange = false;
    ApplyMainHudVisibility(this);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"        if (IsGameplaySpectator()) {
            this->guiBegin->Hide();
            g_Scene.newRoundFlashing = true;
            SetChainActionMenuVisible(false);
            return true;
"############], after: r############"        if (IsGameplaySpectator()) {
            this->guiBegin->Hide();
            g_Scene.newRoundFlashing = false;
            SetChainActionMenuVisible(false);
            return true;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"extern "C" void easytech_ZN10CGameState11ScrollWheelEfff(CGameState *, float, float, float);

static bool SpectatorMapInputBlocked(CGameState *state) {
    return IsGameplayModalOpen() || IsLlmBattleNoticeOpen() || HasPendingBeforeTurnNotices()
"############], after: r############"extern "C" void easytech_ZN10CGameState11ScrollWheelEfff(CGameState *, float, float, float);

static bool spectatorTapCandidate=false;

static bool SpectatorMapInputBlocked(CGameState *state) {
    return IsGameplayModalOpen() || IsLlmBattleNoticeOpen() || HasPendingBeforeTurnNotices()
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    if (SpectatorMapInputBlocked(this)) { this->ResetTouchState(); return; }
    if (!this->firstTouch) {
        this->firstTouch=true; this->firstTouchIndex=index;
        this->firstTouchStartPos[0]=x; this->firstTouchStartPos[1]=y;
"############], after: r############"    if (SpectatorMapInputBlocked(this)) { this->ResetTouchState(); return; }
    if (!this->firstTouch) {
        spectatorTapCandidate=true;
        this->firstTouch=true; this->firstTouchIndex=index;
        this->firstTouchStartPos[0]=x; this->firstTouchStartPos[1]=y;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"        this->touchInertia.TouchBegin(x,y,index);
    } else if (!this->secondTouch && index!=this->firstTouchIndex) {
        this->secondTouch=true; this->secondTouchIndex=index;
        this->touchPos[1][0]=x; this->touchPos[1][1]=y;
"############], after: r############"        this->touchInertia.TouchBegin(x,y,index);
    } else if (!this->secondTouch && index!=this->firstTouchIndex) {
        spectatorTapCandidate=false;
        this->secondTouch=true; this->secondTouchIndex=index;
        this->touchPos[1][0]=x; this->touchPos[1][1]=y;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    const int slot=index==this->firstTouchIndex?0:this->secondTouch&&index==this->secondTouchIndex?1:-1;
    if (slot<0) return;
    const float oldX=this->touchPos[slot][0], oldY=this->touchPos[slot][1];
    const float midX=this->secondTouch?(this->touchPos[0][0]+this->touchPos[1][0])*0.5f:0.0f;
"############], after: r############"    const int slot=index==this->firstTouchIndex?0:this->secondTouch&&index==this->secondTouchIndex?1:-1;
    if (slot<0) return;
    if (this->secondTouch || fabs(x-this->firstTouchStartPos[0])>=15.0f
        || fabs(y-this->firstTouchStartPos[1])>=15.0f) spectatorTapCandidate=false;
    const float oldX=this->touchPos[slot][0], oldY=this->touchPos[slot][1];
    const float midX=this->secondTouch?(this->touchPos[0][0]+this->touchPos[1][0])*0.5f:0.0f;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    if (IsGameplaySpectator()) {
        if (SpectatorMapInputBlocked(this)) { this->ResetTouchState(); return; }
        if (this->firstTouch && index==this->firstTouchIndex) {
            this->touchInertia.TouchEnd(x,y,index);
"############], after: r############"    if (IsGameplaySpectator()) {
        if (SpectatorMapInputBlocked(this)) { this->ResetTouchState(); return; }
        const bool inspect=spectatorTapCandidate && this->firstTouch && !this->secondTouch
            && index==this->firstTouchIndex && fabs(x-this->firstTouchStartPos[0])<15.0f
            && fabs(y-this->firstTouchStartPos[1])<15.0f;
        spectatorTapCandidate=false;
        if (this->firstTouch && index==this->firstTouchIndex) {
            this->touchInertia.TouchEnd(x,y,index);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"            this->secondTouch=false; this->secondTouchIndex=0;
            this->touchInertia.TouchBegin(this->touchPos[0][0],this->touchPos[0][1],this->firstTouchIndex);
        }
        return;
"############], after: r############"            this->secondTouch=false; this->secondTouchIndex=0;
            this->touchInertia.TouchBegin(this->touchPos[0][0],this->touchPos[0][1],this->firstTouchIndex);
        }
        if (inspect) {
            this->touchInertia.Stop();
            auto area=g_Scene.ScreenToArea(x,y);
            if (!area || !area->info.enable) return;
            if (area==g_Scene.GetSelectedArea()) this->UnselectArea();
            else this->SelectArea(area->id);
        }
        return;
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    }
    g_Scene.SelectArea(Areaid);
    if (this->guiTax != nullptr) {
        this->guiTax->SetArea(Areaid);
"############], after: r############"    }
    g_Scene.SelectArea(Areaid);
    if (IsGameplaySpectator()) g_Scene.ClearTargets();
    if (this->guiTax != nullptr) {
        this->guiTax->SetArea(Areaid);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    }

    bool canSeeSelArmy = area->armyCount > 1;
    if (canSeeSelArmy && this->guiSelArmy != nullptr) {
        this->guiSelArmy->SetArea(Areaid);
"############], after: r############"    }

    bool canSeeSelArmy = area->armyCount > (IsGameplaySpectator() ? 0 : 1);
    if (canSeeSelArmy && this->guiSelArmy != nullptr) {
        this->guiSelArmy->SetArea(Areaid);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp", before: &[r############"#include "CountryDisplayName.h"
#include <set>
"############], after: r############"#include "CountryDisplayName.h"
#include "GameplayRules.h"
#include <set>
"############ },
    SourcePatch { path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp", before: &[r############"    CCountry *playerCountry = g_GameManager.GetPlayerCountry();
    CCountry *subjectCountry = ResolveDiplomaticAreaTarget(g_Scene.GetSelectedArea());
    if (subjectCountry == nullptr) {
"############], after: r############"    CCountry *playerCountry = g_GameManager.GetPlayerCountry();
    CCountry *subjectCountry = IsGameplaySpectator() ? GameplaySpectatorCountry()
        : ResolveDiplomaticAreaTarget(g_Scene.GetSelectedArea());
    if (subjectCountry == nullptr) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp", before: &[r############"    CArea *area = g_Scene.GetArea(areaId);
    CCountry *player = g_GameManager.GetPlayerCountry();
    CCountry *target = ResolveDiplomaticAreaTarget(area);
"############], after: r############"    CArea *area = g_Scene.GetArea(areaId);
    CCountry *player = IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry();
    CCountry *target = ResolveDiplomaticAreaTarget(area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp", before: &[r############"    CArea *area = g_Scene.GetSelectedArea();
    CCountry *player = g_GameManager.GetPlayerCountry();
    CCountry *target = ResolveDiplomaticAreaTarget(area);
"############], after: r############"    CArea *area = g_Scene.GetSelectedArea();
    CCountry *player = IsGameplaySpectator()?GameplaySpectatorCountry():g_GameManager.GetPlayerCountry();
    CCountry *target = ResolveDiplomaticAreaTarget(area);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/SelectArmy.cpp", before: &[r############"#include "MainHudConfig.h"
#include "ArmyStackPresentation.h"
"############], after: r############"#include "MainHudConfig.h"
#include "GameplayRules.h"
#include "ArmyStackPresentation.h"
"############ },
    SourcePatch { path: "app/src/main/cpp/code/SelectArmy.cpp", before: &[r############"void GUISelArmy::MoveArmyToFront(int index) {
    CArea *area = g_Scene.GetArea(this->areaId);
"############], after: r############"void GUISelArmy::MoveArmyToFront(int index) {
    if (IsGameplaySpectator()) return;
    CArea *area = g_Scene.GetArea(this->areaId);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/SelectArmy.cpp", before: &[r############"        CCountry *playerCountry = g_GameManager.GetPlayerCountry();
        if (event.info.gui.type == Event::Info::GUIInfo::BUTTON &&
            area != nullptr && area->country == playerCountry) {
"############], after: r############"        CCountry *playerCountry = g_GameManager.GetPlayerCountry();
        if (!IsGameplaySpectator() && event.info.gui.type == Event::Info::GUIInfo::BUTTON &&
            area != nullptr && area->country == playerCountry) {
"############ },
    SourcePatch { path: "app/src/main/cpp/code/guiInteraction/CScene.cpp", before: &[r############"            } else if (RenderArea->country != nullptr) {
                const float flashAlpha = this->newRoundFlashing && !IsAreaFogged(fogOfWar, RenderArea->id) && RenderArea->country == g_GameManager.GetCurCountry()
                        ? this->flashTimer : 1.0f;
"############], after: r############"            } else if (RenderArea->country != nullptr) {
                const float flashAlpha = !IsGameplaySpectator() && this->newRoundFlashing && !IsAreaFogged(fogOfWar, RenderArea->id) && RenderArea->country == g_GameManager.GetCurCountry()
                        ? this->flashTimer : 1.0f;
"############ },
];
