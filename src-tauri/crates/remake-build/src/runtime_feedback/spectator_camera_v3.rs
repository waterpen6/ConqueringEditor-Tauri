use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"    UpdateGameplaySpectatorRound(this);
    UpdateGameplayHud(this);
"############], after: r############"    UpdateGameplaySpectatorRound(this);
    if (IsGameplaySpectator() && IsGameplayModalOpen()) this->ResetTouchState();
    UpdateGameplayHud(this);
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"                time *= (g_GameSettings.speed == 3) ? 1.5 : 2.0;
        }
"############], after: r############"                time *= (g_GameSettings.speed == 3) ? 1.5 : 2.0;
        }
        if (IsGameplaySpectator() && (this->firstTouch || this->secondTouch)) {
            g_Scene.camera.SetAutoFixPos(false);
            g_Scene.camera.isMoving=false;
        }
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"
void CGameState::TouchEnd(float x, float y, int index) {

"############], after: r############"
extern "C" void easytech_ZN10CGameState10TouchBeginEffi(CGameState *, float, float, int);
extern "C" void easytech_ZN10CGameState9TouchMoveEffi(CGameState *, float, float, int);
extern "C" void easytech_ZN10CGameState11ScrollWheelEfff(CGameState *, float, float, float);

static bool SpectatorMapInputBlocked(CGameState *state) {
    return IsGameplayModalOpen() || IsLlmBattleNoticeOpen() || HasPendingBeforeTurnNotices()
        || HasPendingConquestScenarioDecision()
        || (state->guiWarning && (state->guiWarning->flags & GUIElement::SHOWN));
}

static void ZoomSpectatorMap(float x, float y, float scale) {
    float beforeX=x, beforeY=y;
    g_Scene.ScreenToScene(beforeX, beforeY);
    auto &camera=g_Scene.camera;
    camera.SetPosAndScale(camera.centerPos[0], camera.centerPos[1], scale);
    float afterX=x, afterY=y;
    g_Scene.ScreenToScene(afterX, afterY);
    camera.SetPos(camera.centerPos[0]+beforeX-afterX, camera.centerPos[1]+beforeY-afterY, true);
}

void CGameState::TouchBegin(float x, float y, int index) {
    if (!IsGameplaySpectator()) { easytech_ZN10CGameState10TouchBeginEffi(this,x,y,index); return; }
    if (SpectatorMapInputBlocked(this)) { this->ResetTouchState(); return; }
    if (!this->firstTouch) {
        this->firstTouch=true; this->firstTouchIndex=index;
        this->firstTouchStartPos[0]=x; this->firstTouchStartPos[1]=y;
        this->touchPos[0][0]=x; this->touchPos[0][1]=y;
        this->touchInertia.TouchBegin(x,y,index);
    } else if (!this->secondTouch && index!=this->firstTouchIndex) {
        this->secondTouch=true; this->secondTouchIndex=index;
        this->touchPos[1][0]=x; this->touchPos[1][1]=y;
        this->touchInertia.TouchEnd(this->touchPos[0][0],this->touchPos[0][1],this->firstTouchIndex);
        this->touchInertia.Stop();
    }
    this->shouldCameraAutoFixPos=false;
    g_Scene.camera.SetAutoFixPos(false);
    g_Scene.camera.isMoving=false;
}

void CGameState::TouchMove(float x, float y, int index) {
    if (!IsGameplaySpectator()) { easytech_ZN10CGameState9TouchMoveEffi(this,x,y,index); return; }
    if (SpectatorMapInputBlocked(this)) { this->ResetTouchState(); return; }
    if (!this->firstTouch) return;
    const int slot=index==this->firstTouchIndex?0:this->secondTouch&&index==this->secondTouchIndex?1:-1;
    if (slot<0) return;
    const float oldX=this->touchPos[slot][0], oldY=this->touchPos[slot][1];
    const float midX=this->secondTouch?(this->touchPos[0][0]+this->touchPos[1][0])*0.5f:0.0f;
    const float midY=this->secondTouch?(this->touchPos[0][1]+this->touchPos[1][1])*0.5f:0.0f;
    const float oldDistance=this->secondTouch?::hypot(this->touchPos[0][0]-this->touchPos[1][0],this->touchPos[0][1]-this->touchPos[1][1]):0.0f;
    this->touchPos[slot][0]=x; this->touchPos[slot][1]=y;
    g_Scene.camera.SetAutoFixPos(false);
    g_Scene.camera.isMoving=false;
    if (this->secondTouch) {
        const float distance=::hypot(this->touchPos[0][0]-this->touchPos[1][0],this->touchPos[0][1]-this->touchPos[1][1]);
        if (oldDistance>1.0f && distance>1.0f) ZoomSpectatorMap(midX,midY,g_Scene.camera.scale*distance/oldDistance);
        g_Scene.camera.Move(midX-(this->touchPos[0][0]+this->touchPos[1][0])*0.5f,
                            midY-(this->touchPos[0][1]+this->touchPos[1][1])*0.5f,true);
    } else {
        g_Scene.camera.Move(oldX-x,oldY-y,true);
        this->touchInertia.TouchMove(x,y,index);
    }
}

void CGameState::ScrollWheel(float horizontal, float vertical, float depth) {
    if (!IsGameplaySpectator()) { easytech_ZN10CGameState11ScrollWheelEfff(this,horizontal,vertical,depth); return; }
    if (SpectatorMapInputBlocked(this) || this->firstTouch || this->secondTouch) return;
    this->touchInertia.Stop();
    g_Scene.camera.SetAutoFixPos(false);
    g_Scene.camera.isMoving=false;
    // The engine wheel contract uses the second axis, at 0.1 scale per step.
    g_Scene.camera.SetPosAndScale(g_Scene.camera.centerPos[0],g_Scene.camera.centerPos[1],g_Scene.camera.scale+vertical*0.1f);
}

void CGameState::TouchEnd(float x, float y, int index) {
    if (IsGameplaySpectator()) {
        if (SpectatorMapInputBlocked(this)) { this->ResetTouchState(); return; }
        if (this->firstTouch && index==this->firstTouchIndex) {
            this->touchInertia.TouchEnd(x,y,index);
            if (this->secondTouch) {
                this->firstTouchIndex=this->secondTouchIndex;
                this->touchPos[0][0]=this->touchPos[1][0]; this->touchPos[0][1]=this->touchPos[1][1];
                this->secondTouch=false; this->secondTouchIndex=0;
                this->touchInertia.TouchBegin(this->touchPos[0][0],this->touchPos[0][1],this->firstTouchIndex);
            } else { this->firstTouch=false; this->firstTouchIndex=0; }
        } else if (this->secondTouch && index==this->secondTouchIndex) {
            this->secondTouch=false; this->secondTouchIndex=0;
            this->touchInertia.TouchBegin(this->touchPos[0][0],this->touchPos[0][1],this->firstTouchIndex);
        }
        return;
    }

"############ },
];
