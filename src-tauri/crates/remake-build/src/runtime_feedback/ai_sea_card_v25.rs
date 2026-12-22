use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"bool CGameState::mainGameButtonCardCheck(const Event *event) {
    if (event->info.gui.ptr != this->gameButtonCard){
        return false;
    }
    if (g_GameManager.IsManipulate() || (IsGameplaySpectator() && !IsGameplayModalOpen())) {
        this->ResetTouchState();
        if (this->guiBuyCard != nullptr && this->guiBuyCard->cardCanTarget) {
            this->guiBuyCard->ReleaseTarget();
            if (this->gameButtonCardRemove != nullptr) this->gameButtonCardRemove->Hide();
            if (this->gameButtonCard != nullptr) this->gameButtonCard->Show();
            if (this->guiSmallCard != nullptr) this->guiSmallCard->Hide();
            this->buyingCard = false;
        }
        if (this->guiBuyCard == nullptr) {
            return true;
        }
        GUIManager::Instance()->MoveToFront(this->guiBuyCard);
        this->guiBuyCard->ResetCardState();
        this->guiBuyCard->Show();
        PlayGameSE(CARD_INTERFACE_WAV);
    }
    return true;
}
"############], after: r############"bool CGameState::mainGameButtonCardCheck(const Event *event) {
    if (event->info.gui.ptr != this->gameButtonCard){
        return false;
    }
    if (g_GameManager.IsManipulate() || (IsGameplaySpectator() && !IsGameplayModalOpen())) {
        this->ResetTouchState();
        if (this->guiBuyCard != nullptr && this->guiBuyCard->cardCanTarget) {
            this->guiBuyCard->ReleaseTarget();
            if (this->gameButtonCardRemove != nullptr) this->gameButtonCardRemove->Hide();
            if (this->gameButtonCard != nullptr) this->gameButtonCard->Show();
            if (this->guiSmallCard != nullptr) this->guiSmallCard->Hide();
            this->buyingCard = false;
            return true;
        }
        if (this->guiBuyCard == nullptr) {
            return true;
        }
        GUIManager::Instance()->MoveToFront(this->guiBuyCard);
        this->guiBuyCard->ResetCardState();
        this->guiBuyCard->Show();
        PlayGameSE(CARD_INTERFACE_WAV);
    }
    return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"bool CGameState::mainGameButtonCardRemoveCheck(const Event *event){
    if (event->info.gui.ptr != this->gameButtonCardRemove){
        return false;
    }
    if (this->gameButtonCardRemove != nullptr) this->gameButtonCardRemove->Hide();
    if (this->gameButtonCard != nullptr) this->gameButtonCard->Show();
    if (this->guiSmallCard != nullptr) this->guiSmallCard->Hide();
    if (this->guiBuyCard != nullptr) this->guiBuyCard->ReleaseTarget();
    return true;
}
"############], after: r############"bool CGameState::mainGameButtonCardRemoveCheck(const Event *event){
    if (event->info.gui.ptr != this->gameButtonCardRemove){
        return false;
    }
    this->ResetTouchState();
    if (this->gameButtonCardRemove != nullptr) this->gameButtonCardRemove->Hide();
    if (this->gameButtonCard != nullptr) this->gameButtonCard->Show();
    if (this->guiSmallCard != nullptr) this->guiSmallCard->Hide();
    if (this->guiBuyCard != nullptr) this->guiBuyCard->ReleaseTarget();
    this->buyingCard = false;
    return true;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/CGameState.cpp", before: &[r############"bool CGameState::guiBuyCardCheck(const Event *event) {
    if (this->guiBuyCard == nullptr){
        return false;
    }

    if (this->guiBuyCard->buttonBack == event->info.gui.ptr){
        this->guiBuyCard->Hide();
        UpdateCustomIntroTuneOverlay(this->guiBuyCard);
        return true;
    }

    if (this->guiBuyCard->buttonOk == event->info.gui.ptr){
        if (IsGameplaySpectator()) return true;
        CardDef *selectedCard = this->guiBuyCard->GetSelCard();
        if (selectedCard != nullptr && selectedCard->id == RESEARCH_CARD
            && selectedCard->type == STRATEGY_TYPE_CARD) {
            CCountry *country = g_GameManager.GetPlayerCountry();
            this->guiBuyCard->ReleaseTarget();
            if (country != nullptr && country->CanBuyCard(selectedCard)) {
                CountryAction action = {CountryAction::CARD_ACTION, selectedCard->id, -1, -1, 0};
                country->Action(action);
            }
            this->buyingCard = false;
            if (this->guiSmallCard != nullptr) this->guiSmallCard->Hide();
            if (this->gameButtonCardRemove != nullptr) this->gameButtonCardRemove->Hide();
            if (this->gameButtonCard != nullptr) this->gameButtonCard->Show();
            this->guiBuyCard->ResetCardState();
            return true;
        }
        if (this->guiBuyCard->GetSelCard() == nullptr || !this->guiBuyCard->cardCanTarget){
            return true;
        }
        if (this->gameButtonCardRemove != nullptr) {
            this->gameButtonCardRemove->Show();
            this->gameButtonCardRemove->Hide();
        }
        if (this->guiSmallCard != nullptr) {
            this->guiSmallCard->SetCard(this->guiBuyCard->GetSelCard());
            this->guiSmallCard->Show();
        }
        return true;
    }
    return false;
}
"############], after: r############"bool CGameState::guiBuyCardCheck(const Event *event) {
    if (this->guiBuyCard == nullptr){
        return false;
    }

    if (this->guiBuyCard->buttonBack == event->info.gui.ptr){
        this->guiBuyCard->Hide();
        UpdateCustomIntroTuneOverlay(this->guiBuyCard);
        return true;
    }

    if (this->guiBuyCard->buttonOk == event->info.gui.ptr){
        if (IsGameplaySpectator()) return true;
        CardDef *selectedCard = this->guiBuyCard->GetSelCard();
        if (selectedCard != nullptr && selectedCard->id == RESEARCH_CARD
            && selectedCard->type == STRATEGY_TYPE_CARD) {
            CCountry *country = g_GameManager.GetPlayerCountry();
            this->guiBuyCard->ReleaseTarget();
            if (country != nullptr && country->CanBuyCard(selectedCard)) {
                CountryAction action = {CountryAction::CARD_ACTION, selectedCard->id, -1, -1, 0};
                country->Action(action);
            }
            this->buyingCard = false;
            if (this->guiSmallCard != nullptr) this->guiSmallCard->Hide();
            if (this->gameButtonCardRemove != nullptr) this->gameButtonCardRemove->Hide();
            if (this->gameButtonCard != nullptr) this->gameButtonCard->Show();
            this->guiBuyCard->ResetCardState();
            return true;
        }
        if (this->guiBuyCard->GetSelCard() == nullptr || !this->guiBuyCard->cardCanTarget){
            return true;
        }
        if (this->gameButtonCardRemove != nullptr) {
            this->gameButtonCardRemove->Show();
        }
        if (this->gameButtonCard != nullptr) this->gameButtonCard->Hide();
        if (this->guiSmallCard != nullptr) {
            this->guiSmallCard->SetCard(this->guiBuyCard->GetSelCard());
            this->guiSmallCard->Show();
        }
        return true;
    }
    return false;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/DiplomacySystem.cpp", before: &[r############"bool CanCountryOccupyTerritory(const CCountry *attacker, const CCountry *target,
                               bool aiControlled) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
        return true;
    }
    if (relation == DIPLOMACY_RELATION_ALLIANCE) {
        return attacker->alliance != target->alliance &&
               g_diplomacy.allowAlliedOccupation;
    }
    return CanCountryInitiateAttack(attacker, target, aiControlled);
}

bool SetDiplomaticRelationByAlliance(int firstAlliance, int secondAlliance,
"############], after: r############"bool CanCountryOccupyTerritory(const CCountry *attacker, const CCountry *target,
                               bool aiControlled) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!g_diplomacy.enabled) {
        return LegacyEnemy(attacker, target);
    }
    if (!IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return LegacyEnemy(attacker, target);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation == DIPLOMACY_RELATION_WAR) {
        return true;
    }
    if (relation == DIPLOMACY_RELATION_ALLIANCE) {
        return attacker->alliance != target->alliance &&
               g_diplomacy.allowAlliedOccupation;
    }
    return CanCountryInitiateAttack(attacker, target, aiControlled);
}

bool CanCountryOccupyArea(const CCountry *attacker, const CArea *area, bool aiControlled) {
    return attacker != nullptr && area != nullptr &&
        (area->info.sea || CanCountryOccupyTerritory(attacker, area->country, aiControlled));
}

bool SetDiplomaticRelationByAlliance(int firstAlliance, int secondAlliance,
"############ },
    SourcePatch { path: "app/src/main/cpp/code/DiplomacySystem.cpp", before: &[r############"bool RegisterDiplomaticOccupation(CCountry *attacker, CCountry *target, const char *reason) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!g_diplomacy.enabled ||
        !IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation != DIPLOMACY_RELATION_ALLIANCE) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
    if (attacker->alliance == target->alliance || !g_diplomacy.allowAlliedOccupation) {
        return false;
    }
    if (g_diplomacy.alliedOccupationPolicy == DIPLOMACY_BETRAYAL_WAR) {
        int removed = RemoveDirectAlliances(g_diplomacy, attacker->alliance);
        bool changed = SetDiplomaticRelationByAlliance(
                attacker->alliance, target->alliance, DIPLOMACY_RELATION_WAR,
                reason != nullptr ? reason : "allied territory occupation");
        WriteNativeLog("Diplomacy", "allied occupation removed alliances=%d attacker=%d target=%d",
                       removed, attacker->alliance, target->alliance);
        return changed;
    }
    WriteNativeLog("Diplomacy", "allied occupation kept relation %d-%d reason=%s",
                   attacker->alliance, target->alliance,
                   reason != nullptr ? reason : "allied territory occupation");
    return true;
}
"############], after: r############"bool RegisterDiplomaticOccupation(CCountry *attacker, CCountry *target, const char *reason) {
    if (attacker == nullptr) {
        return false;
    }
    if (target == nullptr || attacker == target) {
        return true;
    }
    if (!g_diplomacy.enabled ||
        !IsValidAlliance(attacker->alliance) || !IsValidAlliance(target->alliance)) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
    DiplomaticRelationState relation = GetDiplomaticRelation(attacker, target);
    if (relation != DIPLOMACY_RELATION_ALLIANCE) {
        return RegisterDiplomaticHostility(attacker, target, reason);
    }
    if (attacker->alliance == target->alliance || !g_diplomacy.allowAlliedOccupation) {
        return false;
    }
    if (g_diplomacy.alliedOccupationPolicy == DIPLOMACY_BETRAYAL_WAR) {
        int removed = RemoveDirectAlliances(g_diplomacy, attacker->alliance);
        bool changed = SetDiplomaticRelationByAlliance(
                attacker->alliance, target->alliance, DIPLOMACY_RELATION_WAR,
                reason != nullptr ? reason : "allied territory occupation");
        WriteNativeLog("Diplomacy", "allied occupation removed alliances=%d attacker=%d target=%d",
                       removed, attacker->alliance, target->alliance);
        return changed;
    }
    WriteNativeLog("Diplomacy", "allied occupation kept relation %d-%d reason=%s",
                   attacker->alliance, target->alliance,
                   reason != nullptr ? reason : "allied territory occupation");
    return true;
}

bool RegisterDiplomaticAreaOccupation(CCountry *attacker, const CArea *area, const char *reason) {
    return attacker != nullptr && area != nullptr &&
        (area->info.sea || RegisterDiplomaticOccupation(attacker, area->country, reason));
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/DiplomacySystem.h", before: &[r############"                               bool aiControlled);
bool RegisterDiplomaticHostility(CCountry *attacker, CCountry *target, const char *reason);
bool RegisterDiplomaticOccupation(CCountry *attacker, CCountry *target, const char *reason);
bool SetDiplomaticRelationByAlliance(int firstAlliance, int secondAlliance,
"############], after: r############"                               bool aiControlled);
// Territory ownership does not block sea passage; unit and movement rules still apply.
bool CanCountryOccupyArea(const CCountry *attacker, const CArea *area, bool aiControlled);
bool RegisterDiplomaticHostility(CCountry *attacker, CCountry *target, const char *reason);
bool RegisterDiplomaticOccupation(CCountry *attacker, CCountry *target, const char *reason);
bool RegisterDiplomaticAreaOccupation(CCountry *attacker, const CArea *area, const char *reason);
bool SetDiplomaticRelationByAlliance(int firstAlliance, int secondAlliance,
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"std::string Identity(CArmy *army) {
    if (const auto id = PlanningArmyIdentity(army)) return *id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const auto id = PlanningArmyIdentity(army); return id ? *id : std::string{};
}
bool Hostile(CCountry *country, CArea *area) {
    return area && area->country && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country));
}
Road &Routes(CArmy *army) {
    const int source = PlanningArmyArea(army);
    const int budget=army->basicAbilities?static_cast<int>(std::min(1000000LL,std::max(0,army->basicAbilities->movement)*2LL)):0;
    if(!roads.count(army)&&roads.size()>=4096) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    auto &road = roads[army];
    road.used=++roadClock;
    if (road.source == source && road.budget==budget && road.movement==army->movement &&
        road.active==army->active && road.dependency.Valid()) return road;
    PlanningReadScope read(road.dependency);
    WatchPlanningRules();
    road.revision=++roadRevision;
    roadCells-=road.nodes.size();estimateCells-=road.estimates.size();
    road.source = source; road.budget=budget; road.nodes.clear(); road.estimates.clear(); road.positions.Clear();
    road.movement=army->movement;road.active=army->active;
    road.mobilizeRevision=0;
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    PlanningArea(source);
    const auto ability = army->basicAbilities;
    struct Scratch {
        std::vector<RoadNode> nodes;
        std::vector<unsigned int> visited;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &nodes=scratch.nodes;
    auto &visited=scratch.visited;
    auto &generation=scratch.generation;
    nodes.resize(g_Scene.GetNumAreas()); visited.resize(nodes.size(),0);
    if (++generation == 0) { std::fill(visited.begin(),visited.end(),0); generation=1; }
    std::vector<int> reached{source};
    visited[source]=generation; nodes[source]=RoadNode{};
    using Node = std::tuple<int,int,int>;
    std::priority_queue<Node,std::vector<Node>,std::greater<Node>> queue;
    nodes[source].time = army->active && army->movement > 0 ? 0 : 100;
    nodes[source].cost=0;
    queue.emplace(0,nodes[source].time,source);
    // A long campaign tracks its objective for many turns, but expands only
    // twice this unit's maximum movement, measured with real directional costs.
    while (!queue.empty()) {
        int spent,time,current;std::tie(spent,time,current)=queue.top();queue.pop();
        if (nodes[current].time != time||nodes[current].cost!=spent) continue;
        if(spent>=budget)continue;
        CArea *from = g_Scene.GetArea(current); WatchPlanningTransit(current, owner);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || !to->country) continue;
            if (to->country != owner && !Hostile(owner,to)) continue;
            if (army->IsNavy() && !to->info.sea) continue;
            if (!army->IsNavy() && to->info.sea && !army->HasCard(CARRIER) && !army->IsTransport() && !ability->CanSailWithoutTransport()) continue;
            int speed = NextTurnMovement(army,from);
            if (!from->info.sea && to->info.sea) speed = std::min(speed,NextTurnMovement(army,to));
            const int cost = GetArmyTransitionMovementCost(army,current,next);
            if (speed <= 0 || cost <= 0 || cost > speed) continue;
            if(spent+cost>budget)continue;
            // Capacity blocks this entrance; depleted movement only delays it
            // until next turn and must not erase a long campaign's route.
            if(current==source&&to->country==owner&&!to->CanContainArmy(army))continue;
            int available = (100-time%100)*speed/100;
            if (current == source && time == 0) available = std::min(available,army->movement);
            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                PlanningArea(next);
                if (!CanCountryInitiateAttack(owner,to->country,IsDiplomacyAiControlled(owner))) continue;
                const int fighting = std::max(1,(Strength(to)+ArmyPower(army)-1)/std::max(1,ArmyPower(army)));
                elapsed += fighting*100;
                if (barrier < 0) barrier = next;
            }
            if (elapsed > Horizon*100 || (visited[next]==generation&&
                (nodes[next].cost<spent+cost||(nodes[next].cost==spent+cost&&nodes[next].time<=elapsed))))continue;
            if (visited[next]!=generation) { visited[next]=generation; reached.push_back(next); }
            nodes[next].time=elapsed; nodes[next].step=current==source?next:nodes[current].step;
            nodes[next].cost=spent+cost;nodes[next].barrier=barrier;queue.emplace(spent+cost,elapsed,next);
        }
    }
    std::sort(reached.begin(),reached.end());
    for (int id : reached) road.nodes.emplace_back(id,nodes[id]);
    std::vector<MapAreaSpatialIndex::Entry> positions;
    for (size_t i=0;i<road.nodes.size();++i) if(road.nodes[i].second.step>=0) {
        const auto &info=g_Scene.GetArea(road.nodes[i].first)->info;
        const float x=info.armyPos[0],y=info.armyPos[1];
        positions.push_back({{x,y,x,y},static_cast<int>(i)});
    }
    road.positions.BuildEntries(positions);
    roadCells+=road.nodes.size();
    return road;
}
struct EvaluationDistances {
    int count;
    std::vector<float> values;
    std::vector<int> targets;
    explicit EvaluationDistances(int count):count(count) {}
    float Get(int from,int target) {
        if(count<=0||count>262144||from<0||target<0||from>=count||target>=count)
            return g_Scene.GetTwoAreasDistance(from,target);
        if(values.empty()){values.resize(count);targets.assign(count,-1);}
        if(targets[from]!=target) {
            values[from]=g_Scene.GetTwoAreasDistance(from,target);targets[from]=target;
        }
        return values[from];
    }
};
RoadNode RouteTo(Road &road,int target,bool retainEstimate=true,EvaluationDistances *distances=nullptr) {
    auto reached=std::lower_bound(road.nodes.begin(),road.nodes.end(),target,
        [](const std::pair<int,RoadNode> &node,int id){return node.first<id;});
    if(reached!=road.nodes.end()&&reached->first==target)return reached->second;
    auto cached=road.estimates.find(target);
    if(cached!=road.estimates.end())return cached->second;
    RoadNode best;
    if(road.source<0||target<0)return best;
    auto distanceFrom=[&](int from) {
        return distances?distances->Get(from,target):g_Scene.GetTwoAreasDistance(from,target);
    };
    const float distance=distanceFrom(road.source);
    const auto &point=g_Scene.GetArea(target)->info;
    const float x=point.armyPos[0],y=point.armyPos[1],width=g_Scene.camera.mapSize[0];
    auto lowerBound=[&](const MapAreaSpatialIndex::Bounds &bounds) {
        const float center=bounds.left+(bounds.right-bounds.left)*0.5f;
        const float localX=center+WorldWrap::Delta(center,x,width);
        // Runtime distance truncates squared coordinates before sqrt. Leave a
        // conservative margin for that truncation and float coordinate rounding.
        const float margin=1+8*std::numeric_limits<float>::epsilon()*(std::abs(x)+std::abs(y)+
            std::abs(bounds.left)+std::abs(bounds.right)+std::abs(bounds.top)+std::abs(bounds.bottom));
        return std::max(0.0f,std::max(std::max(bounds.left-localX,localX-bounds.right),
                                    std::max(bounds.top-y,y-bounds.bottom))-margin);
    };
    const int nearest=road.positions.Nearest(distance,lowerBound,[&](int index) {
        return distanceFrom(road.nodes[index].first);
    });
    if(nearest>=0) {
        const auto &entry=road.nodes[nearest];const auto &node=entry.second;
        const float remaining=distanceFrom(entry.first);
        best=node;
        // The spatial estimate is useful for ETA only. It is not evidence that
        // this edge approaches a target on maps with directed or distant links.
        best.step=-1;
        // Outside the search window this is only a direction/ETA estimate.
        // Movement and attack still execute a locally verified edge, never this distance.
        best.time=static_cast<int>(std::min<double>(Horizon*100,
            node.time+remaining*(node.time+100.0)/std::max(1.0f,distance-remaining)));
    }
    if(retainEstimate&&estimateCells<524288) { road.estimates[target]=best;++estimateCells; }
    return best;
}
"############], after: r############"std::string Identity(CArmy *army) {
    if (const auto id = PlanningArmyIdentity(army)) return *id;
    // The existing allocator also persists the identity through the army override extension.
    const int source = PlanningArmyArea(army);
    if (source >= 0) AssignArmyObjective(army, source, 2);
    const auto id = PlanningArmyIdentity(army); return id ? *id : std::string{};
}
bool Hostile(CCountry *country, CArea *area) {
    return area && area->country && area->country != country && !IsFriendly(country, area) &&
        CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country));
}
Road &Routes(CArmy *army) {
    const int source = PlanningArmyArea(army);
    const int budget=army->basicAbilities?static_cast<int>(std::min(1000000LL,std::max(0,army->basicAbilities->movement)*2LL)):0;
    if(!roads.count(army)&&roads.size()>=4096) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    auto &road = roads[army];
    road.used=++roadClock;
    if (road.source == source && road.budget==budget && road.movement==army->movement &&
        road.active==army->active && road.dependency.Valid()) return road;
    PlanningReadScope read(road.dependency);
    WatchPlanningRules();
    road.revision=++roadRevision;
    roadCells-=road.nodes.size();estimateCells-=road.estimates.size();
    road.source = source; road.budget=budget; road.nodes.clear(); road.estimates.clear(); road.positions.Clear();
    road.movement=army->movement;road.active=army->active;
    road.mobilizeRevision=0;
    if (source < 0 || !army->basicAbilities || IsConquestScenarioArmyMovementBlocked(army, source)) return road;
    PlanningArea(source);
    const auto ability = army->basicAbilities;
    struct Scratch {
        std::vector<RoadNode> nodes;
        std::vector<unsigned int> visited;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &nodes=scratch.nodes;
    auto &visited=scratch.visited;
    auto &generation=scratch.generation;
    nodes.resize(g_Scene.GetNumAreas()); visited.resize(nodes.size(),0);
    if (++generation == 0) { std::fill(visited.begin(),visited.end(),0); generation=1; }
    std::vector<int> reached{source};
    visited[source]=generation; nodes[source]=RoadNode{};
    using Node = std::tuple<int,int,int>;
    std::priority_queue<Node,std::vector<Node>,std::greater<Node>> queue;
    nodes[source].time = army->active && army->movement > 0 ? 0 : 100;
    nodes[source].cost=0;
    queue.emplace(0,nodes[source].time,source);
    // A long campaign tracks its objective for many turns, but expands only
    // twice this unit's maximum movement, measured with real directional costs.
    while (!queue.empty()) {
        int spent,time,current;std::tie(spent,time,current)=queue.top();queue.pop();
        if (nodes[current].time != time||nodes[current].cost!=spent) continue;
        if(spent>=budget)continue;
        CArea *from = g_Scene.GetArea(current); WatchPlanningTransit(current, owner);
        if (!from || IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            CArea *to = g_Scene.GetArea(next); WatchPlanningTransit(next, owner);
            if (!to || !to->info.enable || (!to->country && !to->info.sea)) continue;
            if (to->country != owner && !Hostile(owner,to) && !(to->info.sea && to->armyCount==0)) continue;
            if (army->IsNavy() && !to->info.sea) continue;
            if (!army->IsNavy() && to->info.sea && !army->HasCard(CARRIER) && !army->IsTransport() && !ability->CanSailWithoutTransport()) continue;
            int speed = NextTurnMovement(army,from);
            if (!from->info.sea && to->info.sea) speed = std::min(speed,NextTurnMovement(army,to));
            const int cost = GetArmyTransitionMovementCost(army,current,next);
            if (speed <= 0 || cost <= 0 || cost > speed) continue;
            if(spent+cost>budget)continue;
            // Capacity blocks this entrance; depleted movement only delays it
            // until next turn and must not erase a long campaign's route.
            if(current==source&&to->country==owner&&!to->CanContainArmy(army))continue;
            int available = (100-time%100)*speed/100;
            if (current == source && time == 0) available = std::min(available,army->movement);
            int elapsed = time;
            if (available < cost) { elapsed = (time/100+1)*100; available = speed; }
            elapsed = elapsed/100*100 + (speed-available+cost)*100/speed;
            int barrier = nodes[current].barrier;
            if (Hostile(owner,to) && to->armyCount > 0) {
                PlanningArea(next);
                if (!CanCountryInitiateAttack(owner,to->country,IsDiplomacyAiControlled(owner))) continue;
                const int fighting = std::max(1,(Strength(to)+ArmyPower(army)-1)/std::max(1,ArmyPower(army)));
                elapsed += fighting*100;
                if (barrier < 0) barrier = next;
            }
            if (elapsed > Horizon*100 || (visited[next]==generation&&
                (nodes[next].cost<spent+cost||(nodes[next].cost==spent+cost&&nodes[next].time<=elapsed))))continue;
            if (visited[next]!=generation) { visited[next]=generation; reached.push_back(next); }
            nodes[next].time=elapsed; nodes[next].step=current==source?next:nodes[current].step;
            nodes[next].cost=spent+cost;nodes[next].barrier=barrier;queue.emplace(spent+cost,elapsed,next);
        }
    }
    std::sort(reached.begin(),reached.end());
    for (int id : reached) road.nodes.emplace_back(id,nodes[id]);
    std::vector<MapAreaSpatialIndex::Entry> positions;
    for (size_t i=0;i<road.nodes.size();++i) if(road.nodes[i].second.step>=0) {
        const auto &info=g_Scene.GetArea(road.nodes[i].first)->info;
        const float x=info.armyPos[0],y=info.armyPos[1];
        positions.push_back({{x,y,x,y},static_cast<int>(i)});
    }
    road.positions.BuildEntries(positions);
    roadCells+=road.nodes.size();
    return road;
}
struct EvaluationDistances {
    int count;
    std::vector<float> values;
    std::vector<int> targets;
    explicit EvaluationDistances(int count):count(count) {}
    float Get(int from,int target) {
        if(count<=0||count>262144||from<0||target<0||from>=count||target>=count)
            return g_Scene.GetTwoAreasDistance(from,target);
        if(values.empty()){values.resize(count);targets.assign(count,-1);}
        if(targets[from]!=target) {
            values[from]=g_Scene.GetTwoAreasDistance(from,target);targets[from]=target;
        }
        return values[from];
    }
};
RoadNode RouteTo(Road &road,int target,bool retainEstimate=true,EvaluationDistances *distances=nullptr) {
    auto reached=std::lower_bound(road.nodes.begin(),road.nodes.end(),target,
        [](const std::pair<int,RoadNode> &node,int id){return node.first<id;});
    if(reached!=road.nodes.end()&&reached->first==target)return reached->second;
    auto cached=road.estimates.find(target);
    if(cached!=road.estimates.end())return cached->second;
    RoadNode best;
    if(road.source<0||target<0)return best;
    auto distanceFrom=[&](int from) {
        return distances?distances->Get(from,target):g_Scene.GetTwoAreasDistance(from,target);
    };
    const float distance=distanceFrom(road.source);
    const auto &point=g_Scene.GetArea(target)->info;
    const float x=point.armyPos[0],y=point.armyPos[1],width=g_Scene.camera.mapSize[0];
    auto lowerBound=[&](const MapAreaSpatialIndex::Bounds &bounds) {
        const float center=bounds.left+(bounds.right-bounds.left)*0.5f;
        const float localX=center+WorldWrap::Delta(center,x,width);
        // Runtime distance truncates squared coordinates before sqrt. Leave a
        // conservative margin for that truncation and float coordinate rounding.
        const float margin=1+8*std::numeric_limits<float>::epsilon()*(std::abs(x)+std::abs(y)+
            std::abs(bounds.left)+std::abs(bounds.right)+std::abs(bounds.top)+std::abs(bounds.bottom));
        return std::max(0.0f,std::max(std::max(bounds.left-localX,localX-bounds.right),
                                    std::max(bounds.top-y,y-bounds.bottom))-margin);
    };
    const int nearest=road.positions.Nearest(distance,lowerBound,[&](int index) {
        return distanceFrom(road.nodes[index].first);
    });
    if(nearest>=0) {
        const auto &entry=road.nodes[nearest];const auto &node=entry.second;
        const float remaining=distanceFrom(entry.first);
        best=node;
        // The spatial estimate is useful for ETA only. It is not evidence that
        // this edge approaches a target on maps with directed or distant links.
        best.step=-1;
        // Outside the search window this is only a direction/ETA estimate.
        // Movement and attack still execute a locally verified edge, never this distance.
        best.time=static_cast<int>(std::min<double>(Horizon*100,
            node.time+remaining*(node.time+100.0)/std::max(1.0f,distance-remaining)));
    }
    if(retainEstimate&&estimateCells<524288) { road.estimates[target]=best;++estimateCells; }
    return best;
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AICampaign.cpp", before: &[r############"bool FrontlineAdvance(CArmy *army,CArea *source,int &target,int &bonus) {
    // Retain two distinct objectives: a firing position for an unprofitable
    // attack must not hide a route to another front. Both share one bounded search.
    using Label=std::pair<int,int>;
    struct Flow { PlanningDependency dependency; std::vector<std::array<Label,2>> distance; };
    struct Advance { int objective=-1; std::set<int> finished; };
    static std::map<CArmy *,Advance> advances;
    using Profile=std::tuple<int,bool,int,int,int,int,float,bool>;
    static std::map<Profile,Flow> flows;
    static std::uint64_t epoch=0;
    const int count=g_Scene.GetNumAreas();
    if(count<=0||count>4194304)return false;
    if(epoch!=PlanningEpoch()){flows.clear();advances.clear();epoch=PlanningEpoch();}
    auto &board=Navigation();
    const auto ability=army->basicAbilities;
    const int domain=army->IsNavy()?1:(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport()?2:0);
    const bool crossCountry=ability->crossCountry;
    const int speed=NextTurnMovement(army,source);
    const bool radiusAttack=ability->UsesCombatRadius();
    float radius=radiusAttack?army->GetCombatRadius(owner):0;
    if(radiusAttack&&radius<=0&&ability->targetingMode==ARMY_TARGET_AIRSTRIKE)radius=owner->AirstrikeRadius();
    const Profile profile(domain,crossCountry,speed,ability->targetingMode,ability->minRange,ability->maxRange,radius,ability->canOccupy);
    auto found=flows.find(profile);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)*4>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=INT_MAX/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();WatchPlanningGoals();
        board.dependency.Valid();
        flow.distance.assign(count,std::array<Label,2>{{{far,-1},{far,-1}}});
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area) {
            return supports(area)&&(area->country==owner||
                (ability->canOccupy&&area->armyCount==0&&!IsFriendly(owner,area)&&
                 CanCountryOccupyTerritory(owner,area->country,IsDiplomacyAiControlled(owner))));
        };
        using Node=std::tuple<int,int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        auto seed=[&](int id,int bias,int objective) {
            auto &labels=flow.distance[id];
            int slot=labels[0].second==objective?0:labels[1].second==objective?1:1;
            const Label candidate(bias,objective);
            if(candidate>=labels[slot])return;
            labels[slot]=candidate;
            if(labels[1]<labels[0])std::swap(labels[0],labels[1]);
            pending.emplace(bias,id,objective);
        };
        auto biasOf=[&](CArea *area) {
            return static_cast<int>(400LL*std::max(1,speed)*1200/(1200+AreaObjectiveValue(owner,area)));
        };
        std::vector<int> seen(count,-1),depth(count),queue;
        for(int enemy=0;enemy<count;++enemy) {
            CArea *objective=g_Scene.GetArea(enemy);
            if(!std::get<3>(board.cells[enemy])) {
                if(ability->canOccupy&&objective->country!=owner&&transit(objective)&&
                   (Hostile(owner,objective)||(!objective->country&&AreaObjectiveValue(owner,objective)>=500)))
                    seed(enemy,biasOf(objective),enemy);
                continue;
            }
            if(!objective->info.enable||!IsEnemy(owner,objective))continue;
            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(transit(area))seed(id,bias,enemy);
            };
            if(radiusAttack) {
                for(int id:PlanningRadiusAreas(enemy,radius)) {
                    const float distance=g_Scene.GetTwoAreasDistance(id,enemy);
                    if(distance>0&&distance<radius)firingSite(id);
                }
            } else if(ability->targetingMode==ARMY_TARGET_RANGE) {
                // Reverse the directed graph; searching outward from the target
                // would invent firing positions on one-way map connections.
                queue.clear();queue.push_back(enemy);seen[enemy]=enemy;depth[enemy]=0;
                for(size_t index=0;index<queue.size();++index) {
                    const int id=queue[index],distance=depth[id];
                    if(distance>=std::max(1,ability->minRange))firingSite(id);
                    if(distance>=ability->maxRange)continue;
                    for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                        if(seen[incoming]==enemy)continue;
                        seen[incoming]=enemy;depth[incoming]=distance+1;queue.push_back(incoming);
                    }
                }
            } else for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,enemy))firingSite(id);
        }
        while(!pending.empty()) {
            int distance,id,objective;std::tie(distance,id,objective)=pending.top();pending.pop();
            const Label label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            if(!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,id);
                if(cost<=0||cost>speed||distance>far-cost*100LL)continue;
                seed(incoming,distance+cost*100,objective);
            }
        }
    }
    if(flow.distance[source->id][0].first==far)return false;
    auto progress=advances.find(army);
    if(progress==advances.end()&&advances.size()<8192)progress=advances.emplace(army,Advance{}).first;
    if(progress!=advances.end())for(const auto &label:flow.distance[source->id]) {
        if(label.second<0)continue;
        CArea *objective=g_Scene.GetArea(label.second);
        if(objective==source||(objective->armyCount>0&&PlanningAttackReach(owner,army,source,objective)))
            progress->second.finished.insert(label.second);
    }
    std::vector<std::tuple<int,int,int,int,int,int>> candidates;
    const bool remote=IsRemote(army);
    for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
        int remaining=far,objective=-1,continuing=1;
        for(const auto &before:flow.distance[source->id]) {
            if(before.second<0||(progress!=advances.end()&&progress->second.finished.count(before.second)))continue;
            // Without a retained duty, use only the nearest objective, preserving
            // strict descent even when the per-turn tracking budget is full.
            if(progress==advances.end()&&before!=flow.distance[source->id][0])continue;
            for(const auto &after:flow.distance[move.first])if(after.second==before.second&&after.first<before.first) {
                const int priority=progress!=advances.end()&&progress->second.objective==after.second?0:1;
                if(std::make_pair(priority,after.first)<std::make_pair(continuing,remaining)) {
                    continuing=priority;remaining=after.first;objective=after.second;
                }
            }
        }
        if(objective<0)continue;
        // Rank sheltered progress before exposed front cells. Otherwise all eight
        // expensive safety checks can reject the closest cells and hide a safe
        // intermediate move that still uses this turn's remaining movement.
        int exposed=0;
        if(remote&&ExpectedEnemyPower(owner,move.first)>0) {
            const auto contacts=EnemyContacts(move.first);
            if(std::any_of(contacts.begin(),contacts.end(),[](const ThreatContact &contact){return !contact.moveOnly;})) {
                exposed=2;
                CArea *stage=PlanningArea(move.first);
                if(stage->country==owner)for(int i=0;i<stage->armyCount;++i) {
                    CArmy *guard=stage->GetArmy(i);
                    if(guard&&guard->hp>0&&!IsRemote(guard)&&!guard->IsTransport()&&!guard->HasCard(COMMANDER))exposed=1;
                }
            }
        }
        candidates.emplace_back(exposed,continuing,remaining,move.second,move.first,objective);
    }
    const size_t retained=std::min<size_t>(8,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+retained,candidates.end());
    for(size_t i=0;i<retained;++i) {
        int exposed,continuing,remaining,cost,id,objective;
        std::tie(exposed,continuing,remaining,cost,id,objective)=candidates[i];
        if(ConstrainMoveValue(source,g_Scene.GetArea(id),army,1)<=0)continue;
        if(progress!=advances.end())progress->second.objective=objective;
        target=id;bonus=360+cost*20+std::min(360,ArmyPower(army)/2);
        return true;
    }
    return false;
}

bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr,bool idle=false) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       (!idle&&IsLowHealth(army,0.25f))||NeedsRecovery(army)||(!idle&&OperationAssigned(army)))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    // Use the same strictly decreasing topological distance for ordinary and
    // leftover movement. Picture-space distance cannot justify a redeployment.
    Fronts();
    if(readFronts)*readFronts=true;
    target=-1;bonus=0;
    if(written)*written=true;
    return FrontlineAdvance(army,source,target,bonus);
}
struct Choice { CampaignGoal goal; std::vector<int> targets; int time=Unreachable,target=-1; };
Choice EvaluateUncached(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    MAP_TIMING_SCOPE("ai-campaign-evaluate");
    Choice result;
    {
        MAP_TIMING_SCOPE("ai-campaign-goal-targets");
        result.goal=goal; result.targets=CampaignGoalTargets(country,goal);
        if (CampaignGoalDone(country,goal)) return result;
    }
    std::vector<Road *> available;
    std::vector<std::pair<CArmy *,std::uint64_t>> versions;
    const auto enemy=goal.enemy.empty()?nullptr:g_GameManager.FindCountry(goal.enemy.c_str());
    const bool allUnits=!goal.armies.empty()||(enemy&&enemy->defeatType==ARMY);
    {
    MAP_TIMING_SCOPE("ai-campaign-roads");
    for(CArmy *unit:units) if(unit->basicAbilities->canOccupy||allUnits) {
        auto &road=Routes(unit);
        available.push_back(&road);versions.emplace_back(unit,road.revision);
    }
    }
    auto &cached=goalArrivals[allUnits?1:0];
    if(cached.times.size()!=g_Scene.GetNumAreas()) {
        cached.rows.clear();
        cached.roads.clear();cached.times.assign(g_Scene.GetNumAreas(),-1);
        cached.fastest.assign(cached.times.size(),{nullptr,0});
        cached.stamps.assign(cached.times.size(),0);
    }
    if(cached.roads!=versions) {
        if(++cached.generation==0){std::fill(cached.stamps.begin(),cached.stamps.end(),0);cached.generation=1;}
        cached.roads=versions;
    }
    // A changed winner does not invalidate the arrival times of other units.
    // Keep those columns, bounded to 16 MiB per capture/army goal category.
    const bool retainRows=cached.times.size()<=4194304/std::max<size_t>(1,versions.size());
    std::vector<ArrivalCache::Row *> rows;
    for(auto it=cached.rows.begin();it!=cached.rows.end();) {
        if(std::none_of(versions.begin(),versions.end(),[&](const std::pair<CArmy *,std::uint64_t> &v){return v.first==it->first;}))
            it=cached.rows.erase(it);
        else ++it;
    }
    for(const auto &version:versions) {
        auto &row=cached.rows[version.first];
        if(row.revision!=version.second||(retainRows&&row.times.size()!=cached.times.size())) {
            row.revision=version.second;row.changed=cached.generation;
            if(retainRows)row.times.assign(cached.times.size(),-1);
        }
        if(!retainRows)std::vector<int>().swap(row.times);
        rows.push_back(&row);
    }
    const std::map<CArmy *,std::uint64_t> current(versions.begin(),versions.end());
    std::vector<size_t> changedRows;
    for(size_t index=0;index<rows.size();++index)
        if(rows[index]->changed==cached.generation)changedRows.push_back(index);
    // Different armies inspect the same coordinates in this synchronous evaluation.
    // Store the actual runtime result, including integer truncation and wrapping;
    // discard it before any action can change the map.
    EvaluationDistances distances(g_Scene.GetNumAreas());
    auto ensureArrival=[&](int target) {
        int &arrival=cached.times[target];
        const auto stamp=cached.stamps[target];
        if(arrival>=0&&stamp==cached.generation)return;
        auto &fastest=cached.fastest[target];
        const auto old=current.find(fastest.first);
        const bool reset=arrival<0||old==current.end()||old->second!=fastest.second;
        if(reset){arrival=Unreachable;fastest={nullptr,0};}
        // Other goals may not have been queried for several roster changes.
        // Compare every route changed since this target's own last query.
        auto consider=[&](size_t index) {
            int time=retainRows?rows[index]->times[target]:-1;
            if(time<0) {
                // The arrival row already retains this result for the same road
                // revision; avoid a second allocated cache entry for every goal.
                time=RouteTo(*available[index],target,!retainRows,&distances).time;
                if(retainRows)rows[index]->times[target]=time;
            }
            if(!fastest.first||time<arrival){arrival=time;fastest=versions[index];}
        };
        if(!reset&&stamp!=0&&stamp+1==cached.generation) {
            for(size_t index:changedRows)consider(index);
        } else for(size_t index=0;index<available.size();++index) {
            if(reset||rows[index]->changed>stamp)consider(index);
        }
        cached.stamps[target]=cached.generation;
    };
    long long sequential=0,bestPriority=-1; int first=Unreachable,slowest=0;
    {
    MAP_TIMING_SCOPE("ai-campaign-target-scores");
    const auto campaign=longCampaigns.find(country->id);
    for (int target:result.targets) {
        if(campaign!=longCampaigns.end()&&campaign->second.avoidTarget==target&&Round()<campaign->second.avoidUntil){slowest=Unreachable;continue;}
        ensureArrival(target);
        const int arrival=cached.times[target];
        if (arrival==Unreachable) { slowest=Unreachable; continue; }
        sequential+=arrival; slowest=std::max(slowest,arrival);
        first=std::min(first,arrival);
        const long long priority=(160LL+AreaObjectiveValue(country,g_Scene.GetArea(target)))*1000/(100+arrival);
        if(priority>bestPriority){bestPriority=priority;result.target=target;}
    }
    }
    // Parallel targets share a finite army: never price every target as a free independent attack.
    result.time = result.targets.empty()?0:first==Unreachable?Unreachable:slowest==Unreachable?Horizon*150:
        std::max(slowest,static_cast<int>(std::min<long long>(Unreachable,sequential/std::max(1,std::min(3,static_cast<int>(units.size())/4)))));
    for (const auto &resource:goal.resources) {
        int missing=std::max(0,resource.second-GameplayResourceStock(country,resource.first));
        int income=GameplayCountryIncome(country,resource.first);
        if (missing && income<=0) { result.time=std::max(result.time,1200); }
        else if (missing) result.time=std::max(result.time,static_cast<int>(std::min(1000000LL,(missing+static_cast<long long>(income)-1)/income*100)));
    }
    result.time=std::max(result.time,std::max(0,goal.earliest-Gameplay::runtime.completedRounds)*100);
    if (goal.deadline && Round()+(result.time+99)/100>goal.deadline) result.time=Unreachable;
    return result;
}
Choice Evaluate(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    if(goal.enemy.empty()||!goal.areas.empty()||!goal.holdAreas.empty()||!goal.armies.empty()||
       !goal.resources.empty()||goal.earliest||goal.deadline||goal.hold||goal.deny)
        return EvaluateUncached(country,goal,units);
    struct CachedChoice {
        PlanningDependency dependency;
        std::vector<CArmy *> units;
        Choice value;
        int avoid=-1,until=0,defeat=-1;
    };
    static std::map<std::string,CachedChoice> choices;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){choices.clear();epoch=PlanningEpoch();}
    auto found=choices.find(goal.id);
    if(found==choices.end()) {
        if(choices.size()>=64)return EvaluateUncached(country,goal,units);
        found=choices.emplace(std::piecewise_construct,std::forward_as_tuple(goal.id),std::tuple<>()).first;
    }
    const auto current=longCampaigns.find(country->id);
    const int avoid=current==longCampaigns.end()?-1:current->second.avoidTarget;
    const int until=current==longCampaigns.end()?0:current->second.avoidUntil;
    CCountry *enemy=g_GameManager.FindCountry(goal.enemy.c_str());
    const int defeat=enemy?static_cast<int>(enemy->defeatType):-1;
    auto &cached=found->second;
    if(cached.units==units&&cached.value.goal.enemy==goal.enemy&&cached.avoid==avoid&&
       cached.until==until&&cached.defeat==defeat&&cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningGoals();WatchPlanningRules();
    cached.units=units;cached.avoid=avoid;cached.until=until;cached.defeat=defeat;
    cached.value=EvaluateUncached(country,goal,units);
    return cached.value;
}

struct CampaignUnit {
    PlanningDependency dependency;
    std::string identity;
    bool named=false,eligible=false;
    int area=-1,index=-1,power=0;
};
std::map<CArmy *,CampaignUnit> campaignRoster;
std::map<std::string,CArmy *> campaignLive;
std::map<std::string,std::vector<CArmy *>> campaignIdentityMembers;
std::uint64_t campaignRosterEpoch=0;
CCountry *campaignRosterCountry=nullptr;
void RemoveCampaignIdentity(CArmy *army,CampaignUnit &unit) {
    if(!unit.named)return;
    auto group=campaignIdentityMembers.find(unit.identity);
    auto &members=group->second;
    members.erase(std::remove(members.begin(),members.end(),army),members.end());
    if(members.empty()) { campaignLive.erase(unit.identity);campaignIdentityMembers.erase(group); }
    else campaignLive[unit.identity]=members.size()==1?members.front():nullptr;
    unit.named=false;unit.identity.clear();
}
void PublishCampaignIdentity(CArmy *army,const char *identity) {
    auto &unit=campaignRoster.at(army);
    if(unit.named&&identity&&unit.identity==identity)return;
    RemoveCampaignIdentity(army,unit);
    if(!identity)return;
    unit.named=true;unit.identity=identity;
    auto &members=campaignIdentityMembers[unit.identity];members.push_back(army);
    campaignLive[unit.identity]=members.size()==1?army:nullptr;
}
void ClearCampaignRoster() {
    campaignRoster.clear();campaignLive.clear();campaignIdentityMembers.clear();
    campaignRosterEpoch=0;campaignRosterCountry=nullptr;
}
void RefreshCampaignRoster(CCountry *country) {
    static PlanningChangeSet changes;
    const bool fresh=campaignRosterEpoch!=PlanningEpoch()||campaignRosterCountry!=country;
    if(fresh){ClearCampaignRoster();campaignRosterEpoch=PlanningEpoch();campaignRosterCountry=country;}
    if(fresh)for(const auto &entry:PlanningArmies()) {
        CArea *area=g_Scene.GetArea(entry.second);
        if(area&&area->info.enable&&area->country==country)campaignRoster[entry.first];
    }
    else for(int id:changes.Areas()) {
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->info.enable&&area->country==country)
            for(int index=0;index<area->armyCount;++index)if(area->GetArmy(index))campaignRoster[area->GetArmy(index)];
    }
    changes.Clear();
    // Invalidations coalesce while a dependency is invalid, including during a
    // nested forecast rebuild. They cannot serve as unit-lifetime notifications.
    // Reconcile this small cached roster, not the map, before borrowing any army.
    for(auto it=campaignRoster.begin();it!=campaignRoster.end();) {
        CArmy *army=it->first;
        auto &unit=it->second;
        const int id=PlanningArmyArea(army);
        CArea *area=id<0?nullptr:g_Scene.GetArea(id);
        const int index=area?area->GetArmyIdx(army):-1;
        if(!area||!area->info.enable||area->country!=country||index<0||
           army->country!=country||army->hp<=0||!army->basicAbilities) {
            RemoveCampaignIdentity(army,unit);
            it=campaignRoster.erase(it);
            continue;
        }
        if(unit.area!=id||unit.index!=index||!unit.dependency.Valid()) {
            PlanningReadScope read(unit.dependency);PlanningArea(id);WatchPlanningRules();
            PublishCampaignIdentity(army,GetArmyInstanceId(army));
            unit.area=id;unit.index=index;
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&!NeedsRecovery(army)&&
                DefenseAllowsDeparture(area,{army});
            unit.power=unit.eligible?ArmyPower(army):0;
        }
        ++it;
    }
}
void Log(const CampaignState &plan,const char *event) {
    WriteNativeLog("AICampaign","country=%s event=%s goal=%s phase=%d target=%d round=%d eta=%d assigned=%d required=%d completed=%d stalls=%d",
        owner->id,event,plan.goal.c_str(),static_cast<int>(plan.phase),plan.target,Round(),plan.eta,plan.assigned,plan.required,plan.completed,plan.stalls);
}
}

void ResetLongCampaigns() {
    longCampaigns.clear();ClearRoads();ClearArrivals();frontHints.clear();frontDependency.Clear();
    ClearCampaignRoster();
    owner=nullptr;ownerId.clear();roadEpoch=roadClock=frontRevision=0;frontTarget=frontDestination=-1;settled=true;
}
void CampaignActionSettled(CCountry *country) { if (country==owner) settled=true; }
void BeginCampaign(CCountry *country) {
    MAP_TIMING_SCOPE("ai-campaign");
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { ClearRoads();ClearArrivals();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
    ownerId=country->id;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if (!settled && !newRound) return;
    settled=false;
    while(roadCells>524288&&!roads.empty()) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    if(newRound&&plan.stalls>=3) {
        plan.avoidTarget=plan.target;plan.avoidUntil=Round()+2;plan.target=-1;plan.assignments.clear();plan.stalls=0;
        Log(plan,"blocked_target");
    }
    RefreshCampaignRoster(country);
    auto &live=campaignLive;
    std::vector<CArmy *> units;
    for (const auto &entry:campaignRoster) {
        const auto &unit=entry.second;
        if(unit.eligible&&(!unit.named||live.at(unit.identity)==entry.first))units.push_back(entry.first);
    }
    struct RankedArmy { CArmy *army; bool committed; int power,area,index; size_t order; };
    std::vector<RankedArmy> ranked;
    ranked.reserve(units.size());
    for(CArmy *army:units) {
        const auto &unit=campaignRoster.at(army);
        ranked.push_back({army,unit.named&&plan.assignments.count(unit.identity)!=0,unit.power,unit.area,
                          unit.index,ranked.size()});
    }
    const size_t retained=std::min<size_t>(MaxPlanners,ranked.size());
    std::partial_sort(ranked.begin(),ranked.begin()+retained,ranked.end(),[](const RankedArmy &a,const RankedArmy &b){
        if(a.committed!=b.committed)return a.committed;
        if(a.power!=b.power)return a.power>b.power;
        return std::tie(a.area,a.index,a.order)<std::tie(b.area,b.index,b.order);
    });
    units.clear();
    for(size_t i=0;i<retained;++i)units.push_back(ranked[i].army);
    for(auto it=roads.begin();it!=roads.end();) {
        if(!PlanningArmies().count(it->first)||it->first->country!=country) { auto old=it++;EraseRoad(old); } else ++it;
    }
    auto goals=CollectCampaignGoals(country);
    auto existing=std::find_if(goals.begin(),goals.end(),[&](const CampaignGoal &g){return g.id==plan.goal;});
    bool invalid=existing==goals.end() || (existing!=goals.end()&&CampaignGoalDone(country,*existing));
    if(existing!=goals.end()&&CampaignGoalDone(country,*existing)&&plan.phase!=CampaignPhase::Complete){plan.phase=CampaignPhase::Complete;Log(plan,"goal_completed");}
    Choice chosen;
    if(!invalid)chosen=Evaluate(country,*existing,units);
    if(newRound||invalid||plan.stalls>=2) {
        Choice best=chosen;
        for(const auto &goal:goals) { auto candidate=Evaluate(country,goal,units); if(candidate.time<best.time)best=std::move(candidate); }
        // Switching must pay for another concentration of forces; tactical opportunities cannot steal the army.
        if(invalid||chosen.time==Unreachable||best.time+200<chosen.time||plan.stalls>=3)chosen=std::move(best);
    }
    if(chosen.time==Unreachable) {
        // Out-of-horizon targets are not declared impossible; ordinary legal local actions remain available.
        plan.assignments.clear();plan.reserveMoney=plan.reserveIndustry=0;plan.production=-1;plan.reviewed=Round();activeGoal=CampaignGoal{};return;
    }
    if(plan.goal!=chosen.goal.id) {
        const std::string extensions=plan.extensions;
        plan=CampaignState{};plan.extensions=extensions;plan.goal=chosen.goal.id;plan.enemy=chosen.goal.enemy;
        plan.started=plan.lastProgress=Round();plan.eta=Round()+(chosen.time+99)/100;plan.due=Round()+std::min(Horizon,(chosen.time+99)/100)+2;Log(plan,"selected");
    }
    activeGoal=chosen.goal;
    int finalTarget=chosen.target;
    // Preserve useful progress, but reconsider a substantially better nearby endpoint.
    if(plan.stalls<2&&finalTarget>=0&&
       std::find(chosen.targets.begin(),chosen.targets.end(),plan.destination)!=chosen.targets.end()) {
        int previousTime=Unreachable,nextTime=Unreachable;
        for(CArmy *army:units){
            previousTime=std::min(previousTime,RouteTo(army,plan.destination).time);
            nextTime=std::min(nextTime,RouteTo(army,finalTarget).time);
        }
        const long long previousValue=160+AreaObjectiveValue(country,g_Scene.GetArea(plan.destination));
        const long long nextValue=160+AreaObjectiveValue(country,g_Scene.GetArea(finalTarget));
        if(previousTime<Unreachable&&previousValue*(100+nextTime)*5>=nextValue*(100+previousTime)*4)
            finalTarget=plan.destination;
    }
    plan.destination=finalTarget;
    int target=finalTarget,bestRoad=Unreachable;
    for(CArmy *army:units) if(finalTarget>=0) {
        const auto route=RouteTo(army,finalTarget);
        if(route.time<bestRoad){
            bestRoad=route.time;
            CArea *barrier=route.barrier>=0?g_Scene.GetArea(route.barrier):nullptr;
            target=Hostile(country,barrier)&&barrier->armyCount>0?route.barrier:finalTarget;
        }
    }
    const bool newTarget=target!=plan.target;
    if(newTarget) {
        if(plan.target>=0) { CArea *old=g_Scene.GetArea(plan.target); if(old&&old->country==country)++plan.completed; }
        plan.target=target;plan.assignments.clear();plan.observedDistance=plan.observedEnemy=-1;plan.observedReady=0;
        plan.lastProgress=Round();plan.due=Round()+std::max(2,std::min(Horizon,(bestRoad+99)/100))+2;plan.stalls=0;
        Log(plan,"stage_target");
    }
    plan.objectives=chosen.targets;
    CArea *objective=target>=0?g_Scene.GetArea(target):nullptr;
    plan.required=objective?std::max(120,Strength(objective)*5/4+FutureEnemyPower(country,target)/3):0;
    const bool concentrate=objective&&objective->armyCount>0&&AreaObjectiveValue(country,objective)>=500;
    if(concentrate)plan.required=std::max(plan.required,Strength(objective)*3/2+
        FutureEnemyPower(country,target)/2+std::min(800,AreaObjectiveValue(country,objective)/2));
    const int captureNeed=concentrate?2:1;
    int capturers=0;
    plan.assigned=0;
    std::map<int,std::vector<CArmy *>> departing;
    for(auto it=plan.assignments.begin();it!=plan.assignments.end();) {
        auto found=live.find(it->first);
        if(found==live.end()||it->second.target!=target||std::find(units.begin(),units.end(),found->second)==units.end()||
            RouteTo(found->second,target).time==Unreachable){it=plan.assignments.erase(it);continue;}
        CArmy *army=found->second;int source=PlanningArmyArea(army),power=ArmyPower(army);
        if(plan.assigned>=plan.required&&(capturers>=captureNeed||!army->basicAbilities->canOccupy)) {
            it=plan.assignments.erase(it);continue;
        }
        auto leaving=departing[source];leaving.push_back(army);
        if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving)) {it=plan.assignments.erase(it);continue;}
        departing[source]=std::move(leaving);plan.assigned+=power;
        if(army->basicAbilities->canOccupy)++capturers;
        ++it;
    }
    if(objective) {
        std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){return RouteTo(a,target).time<RouteTo(b,target).time;});
        for(CArmy *army:units) {
            const auto route=RouteTo(army,target);
            if(route.time==Unreachable)continue;
            const std::string id=Identity(army);if(id.empty()||plan.assignments.count(id))continue;
            // Generated identities must enter the same collision table immediately.
            PublishCampaignIdentity(army,id.c_str());
            if(plan.assigned>=plan.required && (capturers>=captureNeed||!army->basicAbilities->canOccupy))continue;
            const int source=PlanningArmyArea(army),power=ArmyPower(army);
            auto leaving=departing[source];leaving.push_back(army);
            if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving))continue;
            CampaignAssignment order;order.target=target;order.arrival=Round()+(route.time+99)/100;
            order.role=IsRemote(army)?CampaignRole::Fire:army->basicAbilities->canOccupy?CampaignRole::Capture:CampaignRole::Screen;
            plan.assignments[id]=order;live[id]=army;plan.assigned+=power;departing[source]=std::move(leaving);
            if(army->basicAbilities->canOccupy)++capturers;
        }
    }
    int distance=0,ready=0;
    for(const auto &a:plan.assignments) {
        CArmy *army=live[a.first];const auto route=RouteTo(army,target);distance+=route.time;
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army));
        if(objective&&(PlanningAttackReach(country,army,source,objective)||g_Scene.CheckAdjacent(source->id,target)))ready+=ArmyPower(army);
    }
    const int enemy=Strength(objective);
    const int remaining=static_cast<int>(chosen.targets.size());
    int resources=0;
    for(const auto &resource:activeGoal.resources)resources=static_cast<int>(std::min(100000000LL,resources+static_cast<long long>(std::max(0,resource.second-GameplayResourceStock(country,resource.first)))));
    const bool progress=(plan.observedRemaining>=0&&remaining<plan.observedRemaining)||
        (plan.observedDistance>=0&&distance<plan.observedDistance)||
        (plan.observedEnemy>=0&&enemy<plan.observedEnemy)||ready>plan.observedReady||
        (plan.observedResources>=0&&resources<plan.observedResources)||
        (newRound&&target<0&&activeGoal.earliest>Gameplay::runtime.completedRounds);
    if(progress){plan.lastProgress=Round();plan.stalls=0;}
    else if(newRound&&Round()>plan.due&&Round()>plan.lastProgress+1)++plan.stalls;
    plan.observedRemaining=remaining;plan.observedDistance=distance;plan.observedEnemy=enemy;plan.observedReady=ready;
    plan.observedResources=resources;
    CampaignPhase phase=target<0?CampaignPhase::Hold:ready>=plan.required?CampaignPhase::Breakthrough:
        ready>0?CampaignPhase::Assemble:plan.completed>0?CampaignPhase::Exploit:CampaignPhase::Approach;
    if(phase!=plan.phase){plan.phase=phase;Log(plan,"phase");}
    if(plan.stalls==2&&newRound){plan.assignments.clear();++plan.repairs;ClearRoads();Log(plan,"repair");}
    plan.production=-1;plan.reserveMoney=plan.reserveIndustry=0;
    int supplyDistance=Unreachable;
    std::map<int,int> supplyRoutes;
    int supplyBudget=0;
    if(objective)for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(ability)supplyBudget=std::max(supplyBudget,static_cast<int>(std::min(1000000LL,std::max(0,ability->movement)*2LL)));
    }
    if(objective&&plan.assigned<plan.required) {
        using Node=std::pair<int,int>;std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        pending.emplace(0,target);supplyRoutes[target]=0;
        while(!pending.empty()) {
            const auto node=pending.top();pending.pop();if(supplyRoutes[node.second]!=node.first)continue;
            for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                CArea *area=g_Scene.GetArea(next);if(!area||!area->info.enable||area->country!=country||area->info.sea!=objective->info.sea)continue;
                int cost=node.first+GetAreaTransitionMovementCost(next,node.second);
                auto old=supplyRoutes.find(next);if(cost>supplyBudget||(old!=supplyRoutes.end()&&old->second<=cost))continue;
                supplyRoutes[next]=cost;pending.emplace(cost,next);
            }
        }
    }
    if(plan.assigned<plan.required)for(int id:country->areaIdList){
        CArea *area=g_Scene.GetArea(id);if(!area||!area->info.enable)continue;
        auto supply=supplyRoutes.find(id);if(supply==supplyRoutes.end())continue;
        for(CARD_ID cardId:CObjectDef::Instance()->GetCardIdsForCountry(country->name)){
            CardDef *card=CObjectDef::Instance()->GetCardDef(cardId,country);
            if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD)||!country->CheckCardTargetArea(card,id))continue;
            ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
            if(!ability||ability->movement<=0)continue;
            int distanceToFront=100+(supply->second+ability->movement-1)/ability->movement*100;
            if(distanceToFront<supplyDistance){supplyDistance=distanceToFront;plan.production=id;plan.reserveMoney=country->GetCardPrice(card);plan.reserveIndustry=country->GetCardIndustry(card);}
        }
    }
    plan.eta=Round()+(chosen.time+99)/100;plan.reviewed=Round();
    if(newRound)Log(plan,"review");
}

bool CampaignAllowsAllAt(int target) {
    if(!owner||longCampaigns.find(ownerId)==longCampaigns.end())return true;
    CArea *area=g_Scene.GetArea(target);
    return (area&&area->country==owner&&DefenseNeed(owner,target)>0)||Hostile(owner,area);
}
bool CampaignAllows(CArmy *army,int target) {
    if(!owner||army->country!=owner)return true;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return true;
    const auto id=PlanningArmyIdentity(army);auto order=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(order==p->second.assignments.end())return true;
    if(target==order->second.target)return true;
    // Operations already enforce a two-turn approach and simulate the whole force.
    // The campaign's solo breach estimate must not veto a cooperative local attack.
    // Continuing the strategic target is rewarded by its value-based bonus below.
    return CampaignAllowsAllAt(target);
}
int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return 0;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(a==p->second.assignments.end()||a->second.target!=target)return 0;
    CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(target);
    if(!source||!objective)return 0;
    if(objective->armyCount>0) {
        CArmy *defender=objective->GetArmy(0);
        const auto hit=ForecastCombat(source,source,army,objective,defender,army->hp,defender->hp);
        if(hit.deathChance>0.10)return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counterRisk>0&&hit.killChance<0.90)return 0;
    }
    const int continuity=std::min(1000,160+AreaObjectiveValue(owner,objective)/4);
    return a->second.role==CampaignRole::Fire?continuity*5/4:continuity;
}
bool MobilizeIdleArmy(CArmy *army,int &target,int &bonus) {
    if(!owner||!army||army->country!=owner||GarrisonReserved(army))return false;
    for(const auto &attack:AttackOptions(army))if(attack.second>0)return false;
    // Called only after all scored attacks and assigned moves failed. An old
    // legal-but-unprofitable order must not consume the rest of this turn.
    return MobilizeRear(army,target,bonus,nullptr,nullptr,true);
}

static int CampaignApproach(CArmy *army,CArea *objective,const RoadNode &direct) {
    CArea *source=PlanningArea(PlanningArmyArea(army));
    if(!source||!objective||objective->armyCount<=0||AreaObjectiveValue(owner,objective)<500||
       PlanningAttackReach(owner,army,source,objective))return direct.step;
    std::vector<std::pair<float,int>> candidates;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,objective->id)) {
        CArea *stage=PlanningArea(id);
        if(!stage||!stage->info.enable||stage==source||
           (stage->country!=owner&&(!Hostile(owner,stage)||stage->armyCount>0))||
           !stage->CanContainArmy(army)||!PlanningAttackReach(owner,army,stage,objective))continue;
        candidates.emplace_back(g_Scene.GetTwoAreasDistance(source->id,id),id);
    }
    const size_t count=std::min<size_t>(12,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+count,candidates.end());
    int step=direct.step;
    long long best=LLONG_MAX;
    for(size_t i=0;i<count;++i) {
        CArea *stage=PlanningArea(candidates[i].second);
        const auto route=RouteTo(army,stage->id);
        if(route.time==Unreachable||route.time>direct.time+100||route.barrier>=0||route.step<0||
           !PlanningCanMove(source->id,route.step,source->GetArmyIdx(army)))continue;
        const int power=Strength(stage),capacity=std::max(1,GetAreaUnitCapacity(stage->id));
        const int pressure=ExpectedEnemyPower(owner,stage->id);
        // Distribute the assault across legal entry directions. Existing stacks
        // and capacity are live dependencies, so arrivals release other flanks.
        const long long score=route.time*8LL+GetAreaOccupiedUnitCount(stage)*240LL/capacity+
            std::min(600,power/2)+std::max(0,pressure-power-ArmyPower(army));
        if(score<best){best=score;step=route.step;}
    }
    return step;
}

bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner||NeedsRecovery(army))return false;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return false;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    struct Result { bool offered=false,written=false,fronts=false;int target=-1,bonus=0; };
    auto compute=[&]() {
        Result result;
        if(a==p->second.assignments.end()) {
            result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
            return result;
        }
        if(a->second.role==CampaignRole::Fire) {
            CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(a->second.target);
            if(source&&objective&&objective->armyCount>0&&OperationAssigned(army)&&
               PlanningAttackReach(owner,army,source,objective))return result;
        }
        const auto route=RouteTo(army,a->second.target);
        CArea *objective=PlanningArea(a->second.target);
        result.written=true;result.target=CampaignApproach(army,objective,route);
        result.bonus=std::min(2000,240+AreaObjectiveValue(owner,objective)/2);
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army));
        result.offered=source&&result.target>=0&&PlanningCanMove(source->id,result.target,source->GetArmyIdx(army));
        if(!result.offered)result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
        return result;
    };
    auto publish=[&](const Result &result) {
        // Early failure used to leave both output arguments untouched.
        if(result.written){target=result.target;bonus=result.bonus;}
        return result.offered;
    };
    const int source=PlanningArmyArea(army);int objective=0;
    if(!PlanningScopeActive()||source<0||!ReadPlanningObjective(owner,source,objective))return publish(compute());
    struct CachedMove {
        PlanningDependency dependency;
        Result value;
        int source=-1,target=-1,role=-1;
        bool assigned=false,occupied=false;
        std::uint64_t fronts=0;
    };
    static std::unordered_map<CArmy *,CachedMove> moves;
    static std::uint64_t epoch=0;
    static CCountry *cachedOwner=nullptr;
    if(epoch!=PlanningEpoch()||cachedOwner!=owner){moves.clear();epoch=PlanningEpoch();cachedOwner=owner;}
    auto found=moves.find(army);
    if(found==moves.end()) {
        if(moves.size()>=4096)moves.erase(moves.begin());
        found=moves.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const bool assigned=a!=p->second.assignments.end();
    const int assignedTarget=assigned?a->second.target:-1,role=assigned?static_cast<int>(a->second.role):-1;
    const bool occupied=OperationAssigned(army);
    if(cached.source==source&&cached.assigned==assigned&&cached.target==assignedTarget&&
       cached.role==role&&cached.occupied==occupied&&cached.dependency.Valid()) {
        // New fronts may appear outside the former front's dependency footprint.
        if(cached.value.fronts)Fronts();
        if((!cached.value.fronts||cached.fronts==frontRevision)&&cached.dependency.Valid())return publish(cached.value);
    }
    PlanningReadScope read(cached.dependency);PlanningArea(source);WatchPlanningRules();
    if(assigned)PlanningArea(assignedTarget);
    cached.source=source;cached.assigned=assigned;cached.target=assignedTarget;cached.role=role;cached.occupied=occupied;
    cached.value=compute();cached.fronts=frontRevision;
    return publish(cached.value);
}
std::array<int,4> ReadCampaignMoveInputs(CArmy *army) {
    std::array<int,4> result{};
    if(!owner||army->country!=owner)return result;
    const auto plan=longCampaigns.find(ownerId);
    if(plan==longCampaigns.end())return result;
    result[0]=1;
    const auto identity=PlanningArmyIdentity(army);
    const auto order=identity?plan->second.assignments.find(*identity):plan->second.assignments.end();
    if(order!=plan->second.assignments.end()) {
        result[1]=1;result[2]=order->second.target;result[3]=static_cast<int>(order->second.role);
    }
    return result;
}
void RefreshCampaignMoveInputs(CCountry *country) {
    // Discover new fronts even when outer move results bypass CampaignMove.
    if(owner==country&&owner&&longCampaigns.find(ownerId)!=longCampaigns.end())Fronts();
}
"############], after: r############"bool FrontlineAdvance(CArmy *army,CArea *source,int &target,int &bonus) {
    // Retain two distinct objectives: a firing position for an unprofitable
    // attack must not hide a route to another front. Both share one bounded search.
    using Label=std::pair<int,int>;
    struct Flow { PlanningDependency dependency; std::vector<std::array<Label,2>> distance; };
    struct Advance { int objective=-1; std::set<int> finished; };
    static std::map<CArmy *,Advance> advances;
    using Profile=std::tuple<int,bool,int,int,int,int,float,bool>;
    static std::map<Profile,Flow> flows;
    static std::uint64_t epoch=0;
    const int count=g_Scene.GetNumAreas();
    if(count<=0||count>4194304)return false;
    if(epoch!=PlanningEpoch()){flows.clear();advances.clear();epoch=PlanningEpoch();}
    auto &board=Navigation();
    const auto ability=army->basicAbilities;
    const int domain=army->IsNavy()?1:(army->HasCard(CARRIER)||army->basicAbilities->CanSailWithoutTransport()?2:0);
    const bool crossCountry=ability->crossCountry;
    const int speed=NextTurnMovement(army,source);
    const bool radiusAttack=ability->UsesCombatRadius();
    float radius=radiusAttack?army->GetCombatRadius(owner):0;
    if(radiusAttack&&radius<=0&&ability->targetingMode==ARMY_TARGET_AIRSTRIKE)radius=owner->AirstrikeRadius();
    const Profile profile(domain,crossCountry,speed,ability->targetingMode,ability->minRange,ability->maxRange,radius,ability->canOccupy);
    auto found=flows.find(profile);
    if(found==flows.end()) {
        while(!flows.empty()&&(flows.size()>=32||(flows.size()+1)*static_cast<size_t>(count)*4>4194304))flows.erase(flows.begin());
        found=flows.emplace(std::piecewise_construct,std::forward_as_tuple(profile),std::tuple<>()).first;
    }
    auto &flow=found->second;
    constexpr int far=INT_MAX/4;
    if(!flow.dependency.Valid()) {
        PlanningReadScope read(flow.dependency);WatchPlanningRules();WatchPlanningGoals();
        board.dependency.Valid();
        flow.distance.assign(count,std::array<Label,2>{{{far,-1},{far,-1}}});
        auto supports=[&](CArea *area) { return area->info.enable&&(domain==2||(domain==1)==area->info.sea); };
        auto transit=[&](CArea *area) {
            return supports(area)&&(area->country==owner||
                (area->armyCount==0&&(area->info.sea||
                 (ability->canOccupy&&!IsFriendly(owner,area)&&
                  CanCountryOccupyArea(owner,area,IsDiplomacyAiControlled(owner))))));
        };
        using Node=std::tuple<int,int,int>;
        std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        auto seed=[&](int id,int bias,int objective) {
            auto &labels=flow.distance[id];
            int slot=labels[0].second==objective?0:labels[1].second==objective?1:1;
            const Label candidate(bias,objective);
            if(candidate>=labels[slot])return;
            labels[slot]=candidate;
            if(labels[1]<labels[0])std::swap(labels[0],labels[1]);
            pending.emplace(bias,id,objective);
        };
        auto biasOf=[&](CArea *area) {
            return static_cast<int>(400LL*std::max(1,speed)*1200/(1200+AreaObjectiveValue(owner,area)));
        };
        std::vector<int> seen(count,-1),depth(count),queue;
        for(int enemy=0;enemy<count;++enemy) {
            CArea *objective=g_Scene.GetArea(enemy);
            if(!std::get<3>(board.cells[enemy])) {
                if(ability->canOccupy&&objective->country!=owner&&transit(objective)&&
                   (Hostile(owner,objective)||(!objective->country&&AreaObjectiveValue(owner,objective)>=500)))
                    seed(enemy,biasOf(objective),enemy);
                continue;
            }
            if(!objective->info.enable||!IsEnemy(owner,objective))continue;
            const int bias=biasOf(objective);
            auto firingSite=[&](int id) {
                auto area=g_Scene.GetArea(id);
                if(transit(area))seed(id,bias,enemy);
            };
            if(radiusAttack) {
                for(int id:PlanningRadiusAreas(enemy,radius)) {
                    const float distance=g_Scene.GetTwoAreasDistance(id,enemy);
                    if(distance>0&&distance<radius)firingSite(id);
                }
            } else if(ability->targetingMode==ARMY_TARGET_RANGE) {
                // Reverse the directed graph; searching outward from the target
                // would invent firing positions on one-way map connections.
                queue.clear();queue.push_back(enemy);seen[enemy]=enemy;depth[enemy]=0;
                for(size_t index=0;index<queue.size();++index) {
                    const int id=queue[index],distance=depth[id];
                    if(distance>=std::max(1,ability->minRange))firingSite(id);
                    if(distance>=ability->maxRange)continue;
                    for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                        if(seen[incoming]==enemy)continue;
                        seen[incoming]=enemy;depth[incoming]=distance+1;queue.push_back(incoming);
                    }
                }
            } else for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,enemy))firingSite(id);
        }
        while(!pending.empty()) {
            int distance,id,objective;std::tie(distance,id,objective)=pending.top();pending.pop();
            const Label label(distance,objective);
            if(flow.distance[id][0]!=label&&flow.distance[id][1]!=label)continue;
            const auto &cell=board.cells[id];
            if(!(domain==1?std::get<5>(cell):std::get<4>(cell)))continue;
            for(int incoming:GetIncomingAdjacentAreaIDs(&g_Scene,id)) {
                CArea *area=g_Scene.GetArea(incoming);
                if(!transit(area))continue;
                const int cost=crossCountry?1:GetAreaTransitionMovementCost(incoming,id);
                if(cost<=0||cost>speed||distance>far-cost*100LL)continue;
                seed(incoming,distance+cost*100,objective);
            }
        }
    }
    if(flow.distance[source->id][0].first==far)return false;
    auto progress=advances.find(army);
    if(progress==advances.end()&&advances.size()<8192)progress=advances.emplace(army,Advance{}).first;
    if(progress!=advances.end())for(const auto &label:flow.distance[source->id]) {
        if(label.second<0)continue;
        CArea *objective=g_Scene.GetArea(label.second);
        if(objective==source||(objective->armyCount>0&&PlanningAttackReach(owner,army,source,objective)))
            progress->second.finished.insert(label.second);
    }
    std::vector<std::tuple<int,int,int,int,int,int>> candidates;
    const bool remote=IsRemote(army);
    for(const auto &move:PlanningReachableMoves(source->id,source->GetArmyIdx(army))) {
        int remaining=far,objective=-1,continuing=1;
        for(const auto &before:flow.distance[source->id]) {
            if(before.second<0||(progress!=advances.end()&&progress->second.finished.count(before.second)))continue;
            // Without a retained duty, use only the nearest objective, preserving
            // strict descent even when the per-turn tracking budget is full.
            if(progress==advances.end()&&before!=flow.distance[source->id][0])continue;
            for(const auto &after:flow.distance[move.first])if(after.second==before.second&&after.first<before.first) {
                const int priority=progress!=advances.end()&&progress->second.objective==after.second?0:1;
                if(std::make_pair(priority,after.first)<std::make_pair(continuing,remaining)) {
                    continuing=priority;remaining=after.first;objective=after.second;
                }
            }
        }
        if(objective<0)continue;
        // Rank sheltered progress before exposed front cells. Otherwise all eight
        // expensive safety checks can reject the closest cells and hide a safe
        // intermediate move that still uses this turn's remaining movement.
        int exposed=0;
        if(remote&&ExpectedEnemyPower(owner,move.first)>0) {
            const auto contacts=EnemyContacts(move.first);
            if(std::any_of(contacts.begin(),contacts.end(),[](const ThreatContact &contact){return !contact.moveOnly;})) {
                exposed=2;
                CArea *stage=PlanningArea(move.first);
                if(stage->country==owner)for(int i=0;i<stage->armyCount;++i) {
                    CArmy *guard=stage->GetArmy(i);
                    if(guard&&guard->hp>0&&!IsRemote(guard)&&!guard->IsTransport()&&!guard->HasCard(COMMANDER))exposed=1;
                }
            }
        }
        candidates.emplace_back(exposed,continuing,remaining,move.second,move.first,objective);
    }
    const size_t retained=std::min<size_t>(8,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+retained,candidates.end());
    for(size_t i=0;i<retained;++i) {
        int exposed,continuing,remaining,cost,id,objective;
        std::tie(exposed,continuing,remaining,cost,id,objective)=candidates[i];
        if(ConstrainMoveValue(source,g_Scene.GetArea(id),army,1)<=0)continue;
        if(progress!=advances.end())progress->second.objective=objective;
        target=id;bonus=360+cost*20+std::min(360,ArmyPower(army)/2);
        return true;
    }
    return false;
}

bool MobilizeRear(CArmy *army,int &target,int &bonus,bool *readFronts=nullptr,bool *written=nullptr,bool idle=false) {
    if(readFronts)*readFronts=false;
    if(written)*written=false;
    if(!army->basicAbilities||!army->active||army->movement<=0||army->IsTransport()||
       (!idle&&IsLowHealth(army,0.25f))||NeedsRecovery(army)||(!idle&&OperationAssigned(army)))return false;
    const int sourceId=PlanningArmyArea(army);CArea *source=g_Scene.GetArea(sourceId);
    if(!source||source->country!=owner||IsConquestScenarioArmyMovementBlocked(army,sourceId)||
       !DefenseAllowsDeparture(source,{army}))return false;
    // Use the same strictly decreasing topological distance for ordinary and
    // leftover movement. Picture-space distance cannot justify a redeployment.
    Fronts();
    if(readFronts)*readFronts=true;
    target=-1;bonus=0;
    if(written)*written=true;
    return FrontlineAdvance(army,source,target,bonus);
}
struct Choice { CampaignGoal goal; std::vector<int> targets; int time=Unreachable,target=-1; };
Choice EvaluateUncached(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    MAP_TIMING_SCOPE("ai-campaign-evaluate");
    Choice result;
    {
        MAP_TIMING_SCOPE("ai-campaign-goal-targets");
        result.goal=goal; result.targets=CampaignGoalTargets(country,goal);
        if (CampaignGoalDone(country,goal)) return result;
    }
    std::vector<Road *> available;
    std::vector<std::pair<CArmy *,std::uint64_t>> versions;
    const auto enemy=goal.enemy.empty()?nullptr:g_GameManager.FindCountry(goal.enemy.c_str());
    const bool allUnits=!goal.armies.empty()||(enemy&&enemy->defeatType==ARMY);
    {
    MAP_TIMING_SCOPE("ai-campaign-roads");
    for(CArmy *unit:units) if(unit->basicAbilities->canOccupy||allUnits) {
        auto &road=Routes(unit);
        available.push_back(&road);versions.emplace_back(unit,road.revision);
    }
    }
    auto &cached=goalArrivals[allUnits?1:0];
    if(cached.times.size()!=g_Scene.GetNumAreas()) {
        cached.rows.clear();
        cached.roads.clear();cached.times.assign(g_Scene.GetNumAreas(),-1);
        cached.fastest.assign(cached.times.size(),{nullptr,0});
        cached.stamps.assign(cached.times.size(),0);
    }
    if(cached.roads!=versions) {
        if(++cached.generation==0){std::fill(cached.stamps.begin(),cached.stamps.end(),0);cached.generation=1;}
        cached.roads=versions;
    }
    // A changed winner does not invalidate the arrival times of other units.
    // Keep those columns, bounded to 16 MiB per capture/army goal category.
    const bool retainRows=cached.times.size()<=4194304/std::max<size_t>(1,versions.size());
    std::vector<ArrivalCache::Row *> rows;
    for(auto it=cached.rows.begin();it!=cached.rows.end();) {
        if(std::none_of(versions.begin(),versions.end(),[&](const std::pair<CArmy *,std::uint64_t> &v){return v.first==it->first;}))
            it=cached.rows.erase(it);
        else ++it;
    }
    for(const auto &version:versions) {
        auto &row=cached.rows[version.first];
        if(row.revision!=version.second||(retainRows&&row.times.size()!=cached.times.size())) {
            row.revision=version.second;row.changed=cached.generation;
            if(retainRows)row.times.assign(cached.times.size(),-1);
        }
        if(!retainRows)std::vector<int>().swap(row.times);
        rows.push_back(&row);
    }
    const std::map<CArmy *,std::uint64_t> current(versions.begin(),versions.end());
    std::vector<size_t> changedRows;
    for(size_t index=0;index<rows.size();++index)
        if(rows[index]->changed==cached.generation)changedRows.push_back(index);
    // Different armies inspect the same coordinates in this synchronous evaluation.
    // Store the actual runtime result, including integer truncation and wrapping;
    // discard it before any action can change the map.
    EvaluationDistances distances(g_Scene.GetNumAreas());
    auto ensureArrival=[&](int target) {
        int &arrival=cached.times[target];
        const auto stamp=cached.stamps[target];
        if(arrival>=0&&stamp==cached.generation)return;
        auto &fastest=cached.fastest[target];
        const auto old=current.find(fastest.first);
        const bool reset=arrival<0||old==current.end()||old->second!=fastest.second;
        if(reset){arrival=Unreachable;fastest={nullptr,0};}
        // Other goals may not have been queried for several roster changes.
        // Compare every route changed since this target's own last query.
        auto consider=[&](size_t index) {
            int time=retainRows?rows[index]->times[target]:-1;
            if(time<0) {
                // The arrival row already retains this result for the same road
                // revision; avoid a second allocated cache entry for every goal.
                time=RouteTo(*available[index],target,!retainRows,&distances).time;
                if(retainRows)rows[index]->times[target]=time;
            }
            if(!fastest.first||time<arrival){arrival=time;fastest=versions[index];}
        };
        if(!reset&&stamp!=0&&stamp+1==cached.generation) {
            for(size_t index:changedRows)consider(index);
        } else for(size_t index=0;index<available.size();++index) {
            if(reset||rows[index]->changed>stamp)consider(index);
        }
        cached.stamps[target]=cached.generation;
    };
    long long sequential=0,bestPriority=-1; int first=Unreachable,slowest=0;
    {
    MAP_TIMING_SCOPE("ai-campaign-target-scores");
    const auto campaign=longCampaigns.find(country->id);
    for (int target:result.targets) {
        if(campaign!=longCampaigns.end()&&campaign->second.avoidTarget==target&&Round()<campaign->second.avoidUntil){slowest=Unreachable;continue;}
        ensureArrival(target);
        const int arrival=cached.times[target];
        if (arrival==Unreachable) { slowest=Unreachable; continue; }
        sequential+=arrival; slowest=std::max(slowest,arrival);
        first=std::min(first,arrival);
        const long long priority=(160LL+AreaObjectiveValue(country,g_Scene.GetArea(target)))*1000/(100+arrival);
        if(priority>bestPriority){bestPriority=priority;result.target=target;}
    }
    }
    // Parallel targets share a finite army: never price every target as a free independent attack.
    result.time = result.targets.empty()?0:first==Unreachable?Unreachable:slowest==Unreachable?Horizon*150:
        std::max(slowest,static_cast<int>(std::min<long long>(Unreachable,sequential/std::max(1,std::min(3,static_cast<int>(units.size())/4)))));
    for (const auto &resource:goal.resources) {
        int missing=std::max(0,resource.second-GameplayResourceStock(country,resource.first));
        int income=GameplayCountryIncome(country,resource.first);
        if (missing && income<=0) { result.time=std::max(result.time,1200); }
        else if (missing) result.time=std::max(result.time,static_cast<int>(std::min(1000000LL,(missing+static_cast<long long>(income)-1)/income*100)));
    }
    result.time=std::max(result.time,std::max(0,goal.earliest-Gameplay::runtime.completedRounds)*100);
    if (goal.deadline && Round()+(result.time+99)/100>goal.deadline) result.time=Unreachable;
    return result;
}
Choice Evaluate(CCountry *country,const CampaignGoal &goal,const std::vector<CArmy *> &units) {
    if(goal.enemy.empty()||!goal.areas.empty()||!goal.holdAreas.empty()||!goal.armies.empty()||
       !goal.resources.empty()||goal.earliest||goal.deadline||goal.hold||goal.deny)
        return EvaluateUncached(country,goal,units);
    struct CachedChoice {
        PlanningDependency dependency;
        std::vector<CArmy *> units;
        Choice value;
        int avoid=-1,until=0,defeat=-1;
    };
    static std::map<std::string,CachedChoice> choices;
    static std::uint64_t epoch=0;
    if(epoch!=PlanningEpoch()){choices.clear();epoch=PlanningEpoch();}
    auto found=choices.find(goal.id);
    if(found==choices.end()) {
        if(choices.size()>=64)return EvaluateUncached(country,goal,units);
        found=choices.emplace(std::piecewise_construct,std::forward_as_tuple(goal.id),std::tuple<>()).first;
    }
    const auto current=longCampaigns.find(country->id);
    const int avoid=current==longCampaigns.end()?-1:current->second.avoidTarget;
    const int until=current==longCampaigns.end()?0:current->second.avoidUntil;
    CCountry *enemy=g_GameManager.FindCountry(goal.enemy.c_str());
    const int defeat=enemy?static_cast<int>(enemy->defeatType):-1;
    auto &cached=found->second;
    if(cached.units==units&&cached.value.goal.enemy==goal.enemy&&cached.avoid==avoid&&
       cached.until==until&&cached.defeat==defeat&&cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);WatchPlanningGoals();WatchPlanningRules();
    cached.units=units;cached.avoid=avoid;cached.until=until;cached.defeat=defeat;
    cached.value=EvaluateUncached(country,goal,units);
    return cached.value;
}

struct CampaignUnit {
    PlanningDependency dependency;
    std::string identity;
    bool named=false,eligible=false;
    int area=-1,index=-1,power=0;
};
std::map<CArmy *,CampaignUnit> campaignRoster;
std::map<std::string,CArmy *> campaignLive;
std::map<std::string,std::vector<CArmy *>> campaignIdentityMembers;
std::uint64_t campaignRosterEpoch=0;
CCountry *campaignRosterCountry=nullptr;
void RemoveCampaignIdentity(CArmy *army,CampaignUnit &unit) {
    if(!unit.named)return;
    auto group=campaignIdentityMembers.find(unit.identity);
    auto &members=group->second;
    members.erase(std::remove(members.begin(),members.end(),army),members.end());
    if(members.empty()) { campaignLive.erase(unit.identity);campaignIdentityMembers.erase(group); }
    else campaignLive[unit.identity]=members.size()==1?members.front():nullptr;
    unit.named=false;unit.identity.clear();
}
void PublishCampaignIdentity(CArmy *army,const char *identity) {
    auto &unit=campaignRoster.at(army);
    if(unit.named&&identity&&unit.identity==identity)return;
    RemoveCampaignIdentity(army,unit);
    if(!identity)return;
    unit.named=true;unit.identity=identity;
    auto &members=campaignIdentityMembers[unit.identity];members.push_back(army);
    campaignLive[unit.identity]=members.size()==1?army:nullptr;
}
void ClearCampaignRoster() {
    campaignRoster.clear();campaignLive.clear();campaignIdentityMembers.clear();
    campaignRosterEpoch=0;campaignRosterCountry=nullptr;
}
void RefreshCampaignRoster(CCountry *country) {
    static PlanningChangeSet changes;
    const bool fresh=campaignRosterEpoch!=PlanningEpoch()||campaignRosterCountry!=country;
    if(fresh){ClearCampaignRoster();campaignRosterEpoch=PlanningEpoch();campaignRosterCountry=country;}
    if(fresh)for(const auto &entry:PlanningArmies()) {
        CArea *area=g_Scene.GetArea(entry.second);
        if(area&&area->info.enable&&area->country==country)campaignRoster[entry.first];
    }
    else for(int id:changes.Areas()) {
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->info.enable&&area->country==country)
            for(int index=0;index<area->armyCount;++index)if(area->GetArmy(index))campaignRoster[area->GetArmy(index)];
    }
    changes.Clear();
    // Invalidations coalesce while a dependency is invalid, including during a
    // nested forecast rebuild. They cannot serve as unit-lifetime notifications.
    // Reconcile this small cached roster, not the map, before borrowing any army.
    for(auto it=campaignRoster.begin();it!=campaignRoster.end();) {
        CArmy *army=it->first;
        auto &unit=it->second;
        const int id=PlanningArmyArea(army);
        CArea *area=id<0?nullptr:g_Scene.GetArea(id);
        const int index=area?area->GetArmyIdx(army):-1;
        if(!area||!area->info.enable||area->country!=country||index<0||
           army->country!=country||army->hp<=0||!army->basicAbilities) {
            RemoveCampaignIdentity(army,unit);
            it=campaignRoster.erase(it);
            continue;
        }
        if(unit.area!=id||unit.index!=index||!unit.dependency.Valid()) {
            PlanningReadScope read(unit.dependency);PlanningArea(id);WatchPlanningRules();
            PublishCampaignIdentity(army,GetArmyInstanceId(army));
            unit.area=id;unit.index=index;
            unit.eligible=!IsConquestScenarioArmyMovementBlocked(army,id)&&!IsLowHealth(army,0.25f)&&!NeedsRecovery(army)&&
                DefenseAllowsDeparture(area,{army});
            unit.power=unit.eligible?ArmyPower(army):0;
        }
        ++it;
    }
}
void Log(const CampaignState &plan,const char *event) {
    WriteNativeLog("AICampaign","country=%s event=%s goal=%s phase=%d target=%d round=%d eta=%d assigned=%d required=%d completed=%d stalls=%d",
        owner->id,event,plan.goal.c_str(),static_cast<int>(plan.phase),plan.target,Round(),plan.eta,plan.assigned,plan.required,plan.completed,plan.stalls);
}
}

void ResetLongCampaigns() {
    longCampaigns.clear();ClearRoads();ClearArrivals();frontHints.clear();frontDependency.Clear();
    ClearCampaignRoster();
    owner=nullptr;ownerId.clear();roadEpoch=roadClock=frontRevision=0;frontTarget=frontDestination=-1;settled=true;
}
void CampaignActionSettled(CCountry *country) { if (country==owner) settled=true; }
void BeginCampaign(CCountry *country) {
    MAP_TIMING_SCOPE("ai-campaign");
    if (!country) return;
    if (owner!=country || roadEpoch!=PlanningEpoch()) { ClearRoads();ClearArrivals();roadEpoch=PlanningEpoch();settled=true; }
    owner=country;
    ownerId=country->id;
    auto &plan=longCampaigns[country->id];
    const bool newRound=plan.reviewed!=Round();
    if (!settled && !newRound) return;
    settled=false;
    while(roadCells>524288&&!roads.empty()) {
        auto oldest=std::min_element(roads.begin(),roads.end(),[](const std::pair<CArmy *const,Road> &a,const std::pair<CArmy *const,Road> &b){return a.second.used<b.second.used;});
        EraseRoad(oldest);
    }
    if(newRound&&plan.stalls>=3) {
        plan.avoidTarget=plan.target;plan.avoidUntil=Round()+2;plan.target=-1;plan.assignments.clear();plan.stalls=0;
        Log(plan,"blocked_target");
    }
    RefreshCampaignRoster(country);
    auto &live=campaignLive;
    std::vector<CArmy *> units;
    for (const auto &entry:campaignRoster) {
        const auto &unit=entry.second;
        if(unit.eligible&&(!unit.named||live.at(unit.identity)==entry.first))units.push_back(entry.first);
    }
    struct RankedArmy { CArmy *army; bool committed; int power,area,index; size_t order; };
    std::vector<RankedArmy> ranked;
    ranked.reserve(units.size());
    for(CArmy *army:units) {
        const auto &unit=campaignRoster.at(army);
        ranked.push_back({army,unit.named&&plan.assignments.count(unit.identity)!=0,unit.power,unit.area,
                          unit.index,ranked.size()});
    }
    const size_t retained=std::min<size_t>(MaxPlanners,ranked.size());
    std::partial_sort(ranked.begin(),ranked.begin()+retained,ranked.end(),[](const RankedArmy &a,const RankedArmy &b){
        if(a.committed!=b.committed)return a.committed;
        if(a.power!=b.power)return a.power>b.power;
        return std::tie(a.area,a.index,a.order)<std::tie(b.area,b.index,b.order);
    });
    units.clear();
    for(size_t i=0;i<retained;++i)units.push_back(ranked[i].army);
    for(auto it=roads.begin();it!=roads.end();) {
        if(!PlanningArmies().count(it->first)||it->first->country!=country) { auto old=it++;EraseRoad(old); } else ++it;
    }
    auto goals=CollectCampaignGoals(country);
    auto existing=std::find_if(goals.begin(),goals.end(),[&](const CampaignGoal &g){return g.id==plan.goal;});
    bool invalid=existing==goals.end() || (existing!=goals.end()&&CampaignGoalDone(country,*existing));
    if(existing!=goals.end()&&CampaignGoalDone(country,*existing)&&plan.phase!=CampaignPhase::Complete){plan.phase=CampaignPhase::Complete;Log(plan,"goal_completed");}
    Choice chosen;
    if(!invalid)chosen=Evaluate(country,*existing,units);
    if(newRound||invalid||plan.stalls>=2) {
        Choice best=chosen;
        for(const auto &goal:goals) { auto candidate=Evaluate(country,goal,units); if(candidate.time<best.time)best=std::move(candidate); }
        // Switching must pay for another concentration of forces; tactical opportunities cannot steal the army.
        if(invalid||chosen.time==Unreachable||best.time+200<chosen.time||plan.stalls>=3)chosen=std::move(best);
    }
    if(chosen.time==Unreachable) {
        // Out-of-horizon targets are not declared impossible; ordinary legal local actions remain available.
        plan.assignments.clear();plan.reserveMoney=plan.reserveIndustry=0;plan.production=-1;plan.reviewed=Round();activeGoal=CampaignGoal{};return;
    }
    if(plan.goal!=chosen.goal.id) {
        const std::string extensions=plan.extensions;
        plan=CampaignState{};plan.extensions=extensions;plan.goal=chosen.goal.id;plan.enemy=chosen.goal.enemy;
        plan.started=plan.lastProgress=Round();plan.eta=Round()+(chosen.time+99)/100;plan.due=Round()+std::min(Horizon,(chosen.time+99)/100)+2;Log(plan,"selected");
    }
    activeGoal=chosen.goal;
    int finalTarget=chosen.target;
    // Preserve useful progress, but reconsider a substantially better nearby endpoint.
    if(plan.stalls<2&&finalTarget>=0&&
       std::find(chosen.targets.begin(),chosen.targets.end(),plan.destination)!=chosen.targets.end()) {
        int previousTime=Unreachable,nextTime=Unreachable;
        for(CArmy *army:units){
            previousTime=std::min(previousTime,RouteTo(army,plan.destination).time);
            nextTime=std::min(nextTime,RouteTo(army,finalTarget).time);
        }
        const long long previousValue=160+AreaObjectiveValue(country,g_Scene.GetArea(plan.destination));
        const long long nextValue=160+AreaObjectiveValue(country,g_Scene.GetArea(finalTarget));
        if(previousTime<Unreachable&&previousValue*(100+nextTime)*5>=nextValue*(100+previousTime)*4)
            finalTarget=plan.destination;
    }
    plan.destination=finalTarget;
    int target=finalTarget,bestRoad=Unreachable;
    for(CArmy *army:units) if(finalTarget>=0) {
        const auto route=RouteTo(army,finalTarget);
        if(route.time<bestRoad){
            bestRoad=route.time;
            CArea *barrier=route.barrier>=0?g_Scene.GetArea(route.barrier):nullptr;
            target=Hostile(country,barrier)&&barrier->armyCount>0?route.barrier:finalTarget;
        }
    }
    const bool newTarget=target!=plan.target;
    if(newTarget) {
        if(plan.target>=0) { CArea *old=g_Scene.GetArea(plan.target); if(old&&old->country==country)++plan.completed; }
        plan.target=target;plan.assignments.clear();plan.observedDistance=plan.observedEnemy=-1;plan.observedReady=0;
        plan.lastProgress=Round();plan.due=Round()+std::max(2,std::min(Horizon,(bestRoad+99)/100))+2;plan.stalls=0;
        Log(plan,"stage_target");
    }
    plan.objectives=chosen.targets;
    CArea *objective=target>=0?g_Scene.GetArea(target):nullptr;
    plan.required=objective?std::max(120,Strength(objective)*5/4+FutureEnemyPower(country,target)/3):0;
    const bool concentrate=objective&&objective->armyCount>0&&AreaObjectiveValue(country,objective)>=500;
    if(concentrate)plan.required=std::max(plan.required,Strength(objective)*3/2+
        FutureEnemyPower(country,target)/2+std::min(800,AreaObjectiveValue(country,objective)/2));
    const int captureNeed=concentrate?2:1;
    int capturers=0;
    plan.assigned=0;
    std::map<int,std::vector<CArmy *>> departing;
    for(auto it=plan.assignments.begin();it!=plan.assignments.end();) {
        auto found=live.find(it->first);
        if(found==live.end()||it->second.target!=target||std::find(units.begin(),units.end(),found->second)==units.end()||
            RouteTo(found->second,target).time==Unreachable){it=plan.assignments.erase(it);continue;}
        CArmy *army=found->second;int source=PlanningArmyArea(army),power=ArmyPower(army);
        if(plan.assigned>=plan.required&&(capturers>=captureNeed||!army->basicAbilities->canOccupy)) {
            it=plan.assignments.erase(it);continue;
        }
        auto leaving=departing[source];leaving.push_back(army);
        if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving)) {it=plan.assignments.erase(it);continue;}
        departing[source]=std::move(leaving);plan.assigned+=power;
        if(army->basicAbilities->canOccupy)++capturers;
        ++it;
    }
    if(objective) {
        std::stable_sort(units.begin(),units.end(),[&](CArmy *a,CArmy *b){return RouteTo(a,target).time<RouteTo(b,target).time;});
        for(CArmy *army:units) {
            const auto route=RouteTo(army,target);
            if(route.time==Unreachable)continue;
            const std::string id=Identity(army);if(id.empty()||plan.assignments.count(id))continue;
            // Generated identities must enter the same collision table immediately.
            PublishCampaignIdentity(army,id.c_str());
            if(plan.assigned>=plan.required && (capturers>=captureNeed||!army->basicAbilities->canOccupy))continue;
            const int source=PlanningArmyArea(army),power=ArmyPower(army);
            auto leaving=departing[source];leaving.push_back(army);
            if(!DefenseAllowsDeparture(g_Scene.GetArea(source),leaving))continue;
            CampaignAssignment order;order.target=target;order.arrival=Round()+(route.time+99)/100;
            order.role=IsRemote(army)?CampaignRole::Fire:army->basicAbilities->canOccupy?CampaignRole::Capture:CampaignRole::Screen;
            plan.assignments[id]=order;live[id]=army;plan.assigned+=power;departing[source]=std::move(leaving);
            if(army->basicAbilities->canOccupy)++capturers;
        }
    }
    int distance=0,ready=0;
    for(const auto &a:plan.assignments) {
        CArmy *army=live[a.first];const auto route=RouteTo(army,target);distance+=route.time;
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army));
        if(objective&&(PlanningAttackReach(country,army,source,objective)||g_Scene.CheckAdjacent(source->id,target)))ready+=ArmyPower(army);
    }
    const int enemy=Strength(objective);
    const int remaining=static_cast<int>(chosen.targets.size());
    int resources=0;
    for(const auto &resource:activeGoal.resources)resources=static_cast<int>(std::min(100000000LL,resources+static_cast<long long>(std::max(0,resource.second-GameplayResourceStock(country,resource.first)))));
    const bool progress=(plan.observedRemaining>=0&&remaining<plan.observedRemaining)||
        (plan.observedDistance>=0&&distance<plan.observedDistance)||
        (plan.observedEnemy>=0&&enemy<plan.observedEnemy)||ready>plan.observedReady||
        (plan.observedResources>=0&&resources<plan.observedResources)||
        (newRound&&target<0&&activeGoal.earliest>Gameplay::runtime.completedRounds);
    if(progress){plan.lastProgress=Round();plan.stalls=0;}
    else if(newRound&&Round()>plan.due&&Round()>plan.lastProgress+1)++plan.stalls;
    plan.observedRemaining=remaining;plan.observedDistance=distance;plan.observedEnemy=enemy;plan.observedReady=ready;
    plan.observedResources=resources;
    CampaignPhase phase=target<0?CampaignPhase::Hold:ready>=plan.required?CampaignPhase::Breakthrough:
        ready>0?CampaignPhase::Assemble:plan.completed>0?CampaignPhase::Exploit:CampaignPhase::Approach;
    if(phase!=plan.phase){plan.phase=phase;Log(plan,"phase");}
    if(plan.stalls==2&&newRound){plan.assignments.clear();++plan.repairs;ClearRoads();Log(plan,"repair");}
    plan.production=-1;plan.reserveMoney=plan.reserveIndustry=0;
    int supplyDistance=Unreachable;
    std::map<int,int> supplyRoutes;
    int supplyBudget=0;
    if(objective)for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(ability)supplyBudget=std::max(supplyBudget,static_cast<int>(std::min(1000000LL,std::max(0,ability->movement)*2LL)));
    }
    if(objective&&plan.assigned<plan.required) {
        using Node=std::pair<int,int>;std::priority_queue<Node,std::vector<Node>,std::greater<Node>> pending;
        pending.emplace(0,target);supplyRoutes[target]=0;
        while(!pending.empty()) {
            const auto node=pending.top();pending.pop();if(supplyRoutes[node.second]!=node.first)continue;
            for(int next:GetIncomingAdjacentAreaIDs(&g_Scene,node.second)) {
                CArea *area=g_Scene.GetArea(next);if(!area||!area->info.enable||area->country!=country||area->info.sea!=objective->info.sea)continue;
                int cost=node.first+GetAreaTransitionMovementCost(next,node.second);
                auto old=supplyRoutes.find(next);if(cost>supplyBudget||(old!=supplyRoutes.end()&&old->second<=cost))continue;
                supplyRoutes[next]=cost;pending.emplace(cost,next);
            }
        }
    }
    if(plan.assigned<plan.required)for(int id:country->areaIdList){
        CArea *area=g_Scene.GetArea(id);if(!area||!area->info.enable)continue;
        auto supply=supplyRoutes.find(id);if(supply==supplyRoutes.end())continue;
        for(CARD_ID cardId:CObjectDef::Instance()->GetCardIdsForCountry(country->name)){
            CardDef *card=CObjectDef::Instance()->GetCardDef(cardId,country);
            if(!card||(card->type!=ARMY_TYPE_CARD&&card->type!=NAVY_TYPE_CARD)||!country->CheckCardTargetArea(card,id))continue;
            ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
            if(!ability||ability->movement<=0)continue;
            int distanceToFront=100+(supply->second+ability->movement-1)/ability->movement*100;
            if(distanceToFront<supplyDistance){supplyDistance=distanceToFront;plan.production=id;plan.reserveMoney=country->GetCardPrice(card);plan.reserveIndustry=country->GetCardIndustry(card);}
        }
    }
    plan.eta=Round()+(chosen.time+99)/100;plan.reviewed=Round();
    if(newRound)Log(plan,"review");
}

bool CampaignAllowsAllAt(int target) {
    if(!owner||longCampaigns.find(ownerId)==longCampaigns.end())return true;
    CArea *area=g_Scene.GetArea(target);
    return (area&&area->country==owner&&DefenseNeed(owner,target)>0)||Hostile(owner,area);
}
bool CampaignAllows(CArmy *army,int target) {
    if(!owner||army->country!=owner)return true;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return true;
    const auto id=PlanningArmyIdentity(army);auto order=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(order==p->second.assignments.end())return true;
    if(target==order->second.target)return true;
    // Operations already enforce a two-turn approach and simulate the whole force.
    // The campaign's solo breach estimate must not veto a cooperative local attack.
    // Continuing the strategic target is rewarded by its value-based bonus below.
    return CampaignAllowsAllAt(target);
}
int CampaignTargetBonus(CArmy *army,int target) {
    if(!owner||army->country!=owner)return 0;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return 0;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    if(a==p->second.assignments.end()||a->second.target!=target)return 0;
    CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(target);
    if(!source||!objective)return 0;
    if(objective->armyCount>0) {
        CArmy *defender=objective->GetArmy(0);
        const auto hit=ForecastCombat(source,source,army,objective,defender,army->hp,defender->hp);
        if(hit.deathChance>0.10)return 0;
        if(p->second.phase!=CampaignPhase::Breakthrough&&hit.counterRisk>0&&hit.killChance<0.90)return 0;
    }
    const int continuity=std::min(1000,160+AreaObjectiveValue(owner,objective)/4);
    return a->second.role==CampaignRole::Fire?continuity*5/4:continuity;
}
bool MobilizeIdleArmy(CArmy *army,int &target,int &bonus) {
    if(!owner||!army||army->country!=owner||GarrisonReserved(army))return false;
    for(const auto &attack:AttackOptions(army))if(attack.second>0)return false;
    // Called only after all scored attacks and assigned moves failed. An old
    // legal-but-unprofitable order must not consume the rest of this turn.
    return MobilizeRear(army,target,bonus,nullptr,nullptr,true);
}

static int CampaignApproach(CArmy *army,CArea *objective,const RoadNode &direct) {
    CArea *source=PlanningArea(PlanningArmyArea(army));
    if(!source||!objective||objective->armyCount<=0||AreaObjectiveValue(owner,objective)<500||
       PlanningAttackReach(owner,army,source,objective))return direct.step;
    std::vector<std::pair<float,int>> candidates;
    for(int id:GetIncomingAdjacentAreaIDs(&g_Scene,objective->id)) {
        CArea *stage=PlanningArea(id);
        if(!stage||!stage->info.enable||stage==source||
           (stage->country!=owner&&(!Hostile(owner,stage)||stage->armyCount>0))||
           !stage->CanContainArmy(army)||!PlanningAttackReach(owner,army,stage,objective))continue;
        candidates.emplace_back(g_Scene.GetTwoAreasDistance(source->id,id),id);
    }
    const size_t count=std::min<size_t>(12,candidates.size());
    std::partial_sort(candidates.begin(),candidates.begin()+count,candidates.end());
    int step=direct.step;
    long long best=LLONG_MAX;
    for(size_t i=0;i<count;++i) {
        CArea *stage=PlanningArea(candidates[i].second);
        const auto route=RouteTo(army,stage->id);
        if(route.time==Unreachable||route.time>direct.time+100||route.barrier>=0||route.step<0||
           !PlanningCanMove(source->id,route.step,source->GetArmyIdx(army)))continue;
        const int power=Strength(stage),capacity=std::max(1,GetAreaUnitCapacity(stage->id));
        const int pressure=ExpectedEnemyPower(owner,stage->id);
        // Distribute the assault across legal entry directions. Existing stacks
        // and capacity are live dependencies, so arrivals release other flanks.
        const long long score=route.time*8LL+GetAreaOccupiedUnitCount(stage)*240LL/capacity+
            std::min(600,power/2)+std::max(0,pressure-power-ArmyPower(army));
        if(score<best){best=score;step=route.step;}
    }
    return step;
}

bool CampaignMove(CArmy *army,int &target,int &bonus) {
    if(!owner||army->country!=owner||NeedsRecovery(army))return false;
    auto p=longCampaigns.find(ownerId);if(p==longCampaigns.end())return false;
    const auto id=PlanningArmyIdentity(army);auto a=id?p->second.assignments.find(*id):p->second.assignments.end();
    struct Result { bool offered=false,written=false,fronts=false;int target=-1,bonus=0; };
    auto compute=[&]() {
        Result result;
        if(a==p->second.assignments.end()) {
            result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
            return result;
        }
        if(a->second.role==CampaignRole::Fire) {
            CArea *source=g_Scene.GetArea(PlanningArmyArea(army)),*objective=g_Scene.GetArea(a->second.target);
            if(source&&objective&&objective->armyCount>0&&OperationAssigned(army)&&
               PlanningAttackReach(owner,army,source,objective))return result;
        }
        const auto route=RouteTo(army,a->second.target);
        CArea *objective=PlanningArea(a->second.target);
        result.written=true;result.target=CampaignApproach(army,objective,route);
        result.bonus=std::min(2000,240+AreaObjectiveValue(owner,objective)/2);
        CArea *source=g_Scene.GetArea(PlanningArmyArea(army));
        result.offered=source&&result.target>=0&&PlanningCanMove(source->id,result.target,source->GetArmyIdx(army));
        if(!result.offered)result.offered=MobilizeRear(army,result.target,result.bonus,&result.fronts,&result.written);
        return result;
    };
    auto publish=[&](const Result &result) {
        // Early failure used to leave both output arguments untouched.
        if(result.written){target=result.target;bonus=result.bonus;}
        return result.offered;
    };
    const int source=PlanningArmyArea(army);int objective=0;
    if(!PlanningScopeActive()||source<0||!ReadPlanningObjective(owner,source,objective))return publish(compute());
    struct CachedMove {
        PlanningDependency dependency;
        Result value;
        int source=-1,target=-1,role=-1;
        bool assigned=false,occupied=false;
        std::uint64_t fronts=0;
    };
    static std::unordered_map<CArmy *,CachedMove> moves;
    static std::uint64_t epoch=0;
    static CCountry *cachedOwner=nullptr;
    if(epoch!=PlanningEpoch()||cachedOwner!=owner){moves.clear();epoch=PlanningEpoch();cachedOwner=owner;}
    auto found=moves.find(army);
    if(found==moves.end()) {
        if(moves.size()>=4096)moves.erase(moves.begin());
        found=moves.emplace(std::piecewise_construct,std::forward_as_tuple(army),std::tuple<>()).first;
    }
    auto &cached=found->second;
    const bool assigned=a!=p->second.assignments.end();
    const int assignedTarget=assigned?a->second.target:-1,role=assigned?static_cast<int>(a->second.role):-1;
    const bool occupied=OperationAssigned(army);
    if(cached.source==source&&cached.assigned==assigned&&cached.target==assignedTarget&&
       cached.role==role&&cached.occupied==occupied&&cached.dependency.Valid()) {
        // New fronts may appear outside the former front's dependency footprint.
        if(cached.value.fronts)Fronts();
        if((!cached.value.fronts||cached.fronts==frontRevision)&&cached.dependency.Valid())return publish(cached.value);
    }
    PlanningReadScope read(cached.dependency);PlanningArea(source);WatchPlanningRules();
    if(assigned)PlanningArea(assignedTarget);
    cached.source=source;cached.assigned=assigned;cached.target=assignedTarget;cached.role=role;cached.occupied=occupied;
    cached.value=compute();cached.fronts=frontRevision;
    return publish(cached.value);
}
std::array<int,4> ReadCampaignMoveInputs(CArmy *army) {
    std::array<int,4> result{};
    if(!owner||army->country!=owner)return result;
    const auto plan=longCampaigns.find(ownerId);
    if(plan==longCampaigns.end())return result;
    result[0]=1;
    const auto identity=PlanningArmyIdentity(army);
    const auto order=identity?plan->second.assignments.find(*identity):plan->second.assignments.end();
    if(order!=plan->second.assignments.end()) {
        result[1]=1;result[2]=order->second.target;result[3]=static_cast<int>(order->second.role);
    }
    return result;
}
void RefreshCampaignMoveInputs(CCountry *country) {
    // Discover new fronts even when outer move results bypass CampaignMove.
    if(owner==country&&owner&&longCampaigns.find(ownerId)!=longCampaigns.end())Fronts();
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIPlans.cpp", before: &[r############"    const Contact *FindContact(int key) const {
        const auto found=std::lower_bound(contacts.begin(),contacts.end(),key,
            [](const std::pair<int,Contact> &entry,int id){return entry.first<id;});
        return found!=contacts.end()&&found->first==key?&found->second:nullptr;
    }
    void SetContact(int key,Contact contact) {
        const auto found=std::lower_bound(contacts.begin(),contacts.end(),key,
            [](const std::pair<int,Contact> &entry,int id){return entry.first<id;});
        if(found!=contacts.end()&&found->first==key)found->second=contact;
        else contacts.insert(found,{key,contact});
    }
    int source = -1, budget = -1;
};
struct Contribution { int key, power, likely; bool capture; };
struct ForecastOwner {
    CArmy *army;
    Contribution part;
    ContactState contact;
};
struct ArmyForecast {
    PlanningDependency dependency;
    std::vector<Contribution> contributions;
    std::uint64_t revision=0;
    std::uint64_t appliedRevision[2]{};
};
std::set<CArmy *> &DirtyForecasts() {
    // Forecast dependencies can be destroyed after other translation-unit statics.
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void ForecastInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyForecasts().insert(static_cast<CArmy *>(army));
}
PlanningDependency forecastRosterRules;
struct AppliedForecast {
    ArmyForecast *forecast=nullptr;
    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::map<CArmy *, ArmyForecast> breachArmyForecasts;
std::map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
std::set<int> changedThreats;
std::uint64_t forecastEpoch = 0;
unsigned int victoryRevision = 0;
bool ordinaryForecastPass=false;
struct ThreatLayer {
    bool ordinary=true;
    std::vector<Threat> values;
    std::vector<std::vector<ContactState>> contacts;
    std::vector<std::vector<CArmy *>> armies;
    std::vector<std::vector<ForecastOwner>> owners;
    std::map<CArmy *,std::vector<int>> reach;
    std::map<CArmy *,AppliedForecast> applied;
    std::set<int> changed;
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
        values.swap(threats);contacts.swap(threatContacts);armies.swap(areaThreatArmies);
        owners.swap(forecastOwners);reach.swap(enemyReach);applied.swap(appliedForecasts);
        changed.swap(changedThreats);
    }
};
ThreatLayer ordinaryThreats;

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

void RemoveForecast(CArmy *army, AppliedForecast &forecast) {
    if(forecast.forecast)forecast.forecast->appliedRevision[ordinaryForecastPass?1:0]=0;
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key % g_Scene.GetNumAreas());
    }
    enemyReach.erase(army);
}

void ApplyForecast(CArmy *army, ArmyForecast &forecast, ReachForecast &reach) {
    auto &applied=appliedForecasts[army];
    const int layer=ordinaryForecastPass?1:0;
    if(applied.forecast&&applied.forecast!=&forecast)applied.forecast->appliedRevision[layer]=0;
    const int count=g_Scene.GetNumAreas();
    // Both projections are ordered by target. Preserve unchanged contributors
    // and contact rows instead of removing and reinserting the whole footprint.
    size_t next=0;
    for(const auto &part:applied.contributions) {
        while(next<forecast.contributions.size()&&forecast.contributions[next].key<part.key)++next;
        if(next<forecast.contributions.size()&&forecast.contributions[next].key==part.key)continue;
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key%count);
    }
    auto &reached=enemyReach[army];
    reached.clear();
    auto nextContact=reach.contacts.begin();
    for(const auto &part:forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        ContactState contact{army,reach.source,-1,0,0,false,false,-1,0,0};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
            contact=ContactState{army,reach.source,value.position,value.movement,value.hp,value.occupy,value.moveOnly,
                value.capturePosition,value.captureMovement,value.captureHp};
        }
        ForecastOwner entry{army,part,contact};
        if(owner==owners.end()||owner->army!=army) {
            owners.insert(owner,std::move(entry));changedThreats.insert(part.key%count);
        } else if(owner->contact!=contact||
            std::tie(owner->part.power,owner->part.likely,owner->part.capture)!=
            std::tie(part.power,part.likely,part.capture)) {
            *owner=std::move(entry);changedThreats.insert(part.key%count);
        }
        if(part.key<count)reached.push_back(part.key);
    }
    applied.forecast=&forecast;applied.revision=forecast.revision;applied.contributions=forecast.contributions;
    forecast.appliedRevision[layer]=forecast.revision;
}

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
    int result = 0;
    if (area) for (int i = 0; i < area->armyCount; ++i) result = AddPower(result, ArmyPower(area->GetArmy(i)));
    return result;
}
int Round() { return g_GameManager.currentTurnNumMinusOne; }
bool OffensiveObjective(CCountry *country, CArea *area) {
    return IsEnemy(country, area) || (area->armyCount == 0 && area->country != country &&
        !IsFriendly(country, area) && CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
}
int Importance(CCountry *country, CArea *area) {
    WatchPlanningObjective(area->id);
    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    CCountry *owner=army&&army->country?army->country:source->country;
    const int budget=army&&army->basicAbilities?TurnMovement(army,source):0;
    if(!army||!army->basicAbilities||army->hp<=0||budget<=0||
       IsConquestScenarioArmyMovementBlocked(army,source->id)||!owner||owner->defeated||
       !CanCountryInitiateAttack(owner,country,IsDiplomacyAiControlled(owner))) {
        // An immobilized or otherwise ineligible enemy must also withdraw its
        // previous cached contribution, not leave a phantom capture threat.
        auto applied=appliedForecasts.find(army);
        if(applied!=appliedForecasts.end()) {
            RemoveForecast(army,applied->second);appliedForecasts.erase(applied);
        }
        auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end())known->second.dependency.Clear();
        auto breached=breachArmyForecasts.find(army);
        if(breached!=breachArmyForecasts.end())breached->second.dependency.Clear();
        return;
    }
    if(!breachSeeds.count(army)) {
        const auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end()&&known->second.appliedRevision[ordinaryForecastPass?1:0]==known->second.revision&&
           known->second.dependency.Valid())return;
    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breachSeeds.count(army)?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = ReachFor(army);
    std::vector<ContactState> seedsState;
    const auto seeds=breachSeeds.find(army);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second)
        seedsState.emplace_back(seed.army,seed.source->id,seed.position->id,seed.movement,seed.hp,seed.occupy,seed.moveOnly,
            seed.capturePosition?seed.capturePosition->id:-1,seed.captureMovement,seed.captureHp);
    const bool reusable=projection.dependency.Valid()&&reach.seeds==seedsState;
    const auto applied=appliedForecasts.find(army);
    if(reusable&&applied!=appliedForecasts.end()&&applied->second.forecast==&projection&&applied->second.revision==projection.revision)return;
    if(reusable) { ApplyForecast(army,projection,reach);return; }
    MAP_TIMING_SCOPE("ai-enemy-projection");
    PlanningReadScope projectRead(projection.dependency);
    ++projection.revision;
    projection.contributions.clear();
    PlanningArea(source->id);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    WatchPlanningArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    struct Scratch {
        std::vector<int> remaining,health,targetIndex,contactIndex;
        std::vector<unsigned int> visited,affected,contactSeen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &remaining=scratch.remaining,&health=scratch.health,&targetIndex=scratch.targetIndex;
    auto &visited=scratch.visited,&affected=scratch.affected;
    auto &generation=scratch.generation;
    remaining.resize(count * 4); health.resize(count * 4);
    visited.resize(count * 4, 0); affected.resize(count * 2, 0);
    targetIndex.resize(count*2);
    scratch.contactIndex.resize(count*2);scratch.contactSeen.resize(count*2,0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0);
        std::fill(scratch.contactSeen.begin(),scratch.contactSeen.end(),0);generation = 1;
    }
    // Contacts are updated in queue order. Index the temporary rows directly,
    // then restore key order once, before any consumer reads the finished reach.
    auto findContact=[&](int key)->const ReachForecast::Contact * {
        return scratch.contactSeen[key]==generation?&reach.contacts[scratch.contactIndex[key]].second:nullptr;
    };
    auto setContact=[&](int key,ReachForecast::Contact contact) {
        if(scratch.contactSeen[key]==generation) {
            auto &previous=reach.contacts[scratch.contactIndex[key]].second;
            contact.capturePosition=previous.capturePosition;
            contact.captureMovement=previous.captureMovement;
            contact.captureHp=previous.captureHp;
            previous=contact;
        }
        else {
            scratch.contactSeen[key]=generation;scratch.contactIndex[key]=static_cast<int>(reach.contacts.size());
            reach.contacts.emplace_back(key,contact);
        }
    };
    auto setCapture=[&](int key,int position,int movement,int hp,int cost) {
        if(!findContact(key))setContact(key,{position,movement,hp,true,true});
        auto &contact=reach.contacts[scratch.contactIndex[key]].second;
        const int previousCost=contact.capturePosition<0||army->IsTransport()?1:
            GetArmyTransitionMovementCost(army,contact.capturePosition,key%count);
        if(contact.capturePosition<0||movement-cost>contact.captureMovement-previousCost||
           (movement-cost==contact.captureMovement-previousCost&&hp>contact.captureHp)) {
            contact.capturePosition=position;contact.captureMovement=movement;contact.captureHp=hp;
        }
    };
    int horizon = 0;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        WatchPlanningProjection(id);
        if (!target || !target->info.enable || id == source->id) return;
        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
            targetIndex[key]=static_cast<int>(reach.targets.size());
            reach.targets.emplace_back(key,capture);
        } else {
            reach.targets[targetIndex[key]].second |= capture;
        }
    };
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
        visited[key]=generation;remaining[key]=seed.movement;health[key]=seed.hp;
        pending.emplace(0,seed.movement,seed.position->id,1);
    }
    while (!pending.empty()) {
        int negative, left, current, breached; std::tie(negative, left, current, breached) = pending.top(); pending.pop();
        horizon = -negative;
        if (left != remaining[(horizon * 2 + breached) * count + current]) continue;
        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        WatchPlanningProjection(current);
        if (current != source->id) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0) {
            const int key = (2 + breached) * count + current, restored = TurnMovement(army, position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(army->GetMaxStrength(),projectedHp+CombatRecovery(army));
                pending.emplace(-1, restored, current, breached);
            }
        }
        if (left <= 0) continue;
        ArmyDef *ability = army->basicAbilities;
        auto canOccupyVacated = [&](CArea *target) {
            return target && target->info.enable && ability->canOccupy &&
                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyTerritory(owner,target->country,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()?std::vector<int>{}:PlanningAttackRange(owner,army,position);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);WatchPlanningProjection(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=findContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                setContact(key,{current,left,projectedHp,occupy,false});
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && canOccupyVacated(target) && position->info.sea==target->info.sea &&
                !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff<=0 &&
                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(owner)))
                mark(targetId,true);
        }
        if (army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (current == source->id && army->hp > army->GetMaxStrength() / 2) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    WatchPlanningProjection(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    // Reserve against landing after the last defender leaves, not only after it has left.
                    if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                        GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                        { mark(id, true); setCapture(horizon*count+id,current,left,projectedHp,1); }
                }
            }
        } else {
            for(int target:attackRange)mark(target,false);
        }
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            const int entryCost=GetArmyTransitionMovementCost(army,current,next);
            if(entryCost>left)continue;
            CArea *target = g_Scene.GetArea(next);
            WatchPlanningProjection(next);
            const bool vacantCapture = !army->IsTransport() && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                entryBudget=std::min(entryBudget,TurnMovement(army,target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= entryCost) {
                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                setCapture(key,current,entryBudget,projectedHp,entryCost);
            }
            // Keep the occupation/contact updates above even for a dominated
            // movement route; they are independently used by combat prediction.
            const int key = (horizon * 2 + breached) * count + next;
            if(visited[key]==generation&&remaining[key]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(current,next,entryCost)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    }
    long long totalWeight[2]{};
    std::vector<int> targetWeights(reach.targets.size(),0);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = PlanningArea(id);
        if (area->country == country) {
            int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            if (area->armyCount > 0) {
                CArmy *defender = area->GetArmy(0);
                const auto contact = reach.FindContact(key);
                CArea *position = !contact ? source : g_Scene.GetArea(contact->position);
                const auto battle = ForecastCombat(source, position, army, area, defender, army->hp, defender->hp);
                const long long gain = UnitStrategicValue(defender) * static_cast<long long>(std::min(defender->hp, battle.damage)) / std::max(1, defender->GetMaxStrength());
                const long long loss = UnitStrategicValue(army) * static_cast<long long>(std::min(army->hp, battle.counter)) / std::max(1, army->GetMaxStrength());
                weight += static_cast<int>(std::max(-60LL, std::min(1200LL, (gain - loss) * 3))) + static_cast<int>(battle.killChance * UnitStrategicValue(defender));
            }
            targetWeights[targetIndex] = std::max(20, weight); totalWeight[key / count] += targetWeights[targetIndex];
        }
    }
    const int power = ArmyPower(army);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count, round = key / count;
        int likely = 0;
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight[round] > 0) {
            const int weight = targetWeights[targetIndex];
            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
        }
        projection.contributions.push_back({key, power, likely, entry.second});
    }
    std::sort(projection.contributions.begin(),projection.contributions.end(),
        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
    ApplyForecast(army,projection,reach);
}

struct ThreatSnapshot {
    Threat value;
    std::vector<ContactState> contacts, nextContacts;
};
using ThreatSnapshots=std::map<int,ThreatSnapshot>;

void UpdateThreats(int count,ThreatSnapshots &previous) {
    for (int id : changedThreats) {
        auto saved=previous.emplace(id,ThreatSnapshot{});
        if(saved.second) {
            saved.first->second.value=threats[id];
            saved.first->second.contacts=threatContacts[id];
            saved.first->second.nextContacts=threatContacts[count+id];
        }
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            std::vector<ContactState> contacts;
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part.power);
                strongest = std::max(strongest, part.power);
                likely = AddPower(likely, part.likely); capture |= part.capture;
                if (round == 0) areaThreatArmies[id].push_back(owner.army);
            }
            threatContacts[key] = std::move(contacts);
        }
    }
    changedThreats.clear();
}

void PublishThreatChanges(int count,const ThreatSnapshots &snapshots) {
    for(const auto &saved:snapshots) {
        const int id=saved.first;
        const auto &previous=saved.second.value;
        const auto &next = threats[id];
        // Rebuilt contributions can describe exactly the same threat. Keep all
        // movement, health, occupation and ordering inputs in this comparison.
        if (std::tie(previous.possible,previous.likely,previous.strongest,previous.nextPossible,previous.nextLikely,previous.nextStrongest,previous.capture,previous.nextCapture) !=
            std::tie(next.possible,next.likely,next.strongest,next.nextPossible,next.nextLikely,next.nextStrongest,next.capture,next.nextCapture))
            PlanningThreatChanged(id);
        else if(saved.second.contacts!=threatContacts[id]||saved.second.nextContacts!=threatContacts[count+id])
            PlanningContactsChanged(id);
    }
}
}

int CombatRecovery(CArmy *army) {
    int value=std::max(0,GetArmyAbility(army->level)->turnRecovery);
    if(army->HasCard(COMMANDER)&&army->country)
        value=std::max(value,GetCommanderAbility(army->country->GetCommanderLevel())->armyAbility.turnRecovery);
    return value;
}
int CombatMovementAfterAttack(CArmy *army, CArea *target, int budget, bool killed, bool defendersRemain) {
    const auto ability=army->basicAbilities;
    if(target->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)return 0;
    if(killed&&defendersRemain&&ability->retainMovementOnKill)return budget;
    return std::max(0,budget-std::max(1,ability->attackCost));
}

namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
    for(int i=0;i<area->armyCount;++i)result.emplace_back(area->GetArmy(i));
    return result;
}

DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
                               int removedSource, std::vector<ThreatContact> *breakthrough=nullptr) {
    MAP_TIMING_SCOPE("ai-defense-assault");
    PlanningArea(area->id);
    for (const auto &guard : guards) PlanningArea(PlanningArmyArea(guard.army));
    // Move-in inserts at the front. Later arrivals precede survivors from the
    // earlier wave, while stationary units retain their actual stack order.
    std::reverse(guards.begin(),guards.end());
    std::stable_sort(guards.begin(),guards.end(),[&](const DefenseUnit &a,const DefenseUnit &b){
        if(a.arrival!=b.arrival)return a.arrival>b.arrival;
        const int x=area->GetArmyIdx(a.army),y=area->GetArmyIdx(b.army);
        if((x>=0)!=(y>=0))return x<0;
        return x>=0&&y>=0&&x<y;
    });
    std::vector<int> hp;
    for(const auto &guard:guards)hp.push_back(guard.hp<0?guard.army->hp:guard.hp);
    struct Attacker {
        ThreatContact contact; int hp, movement; bool used=false, withdrawn=false;
        explicit Attacker(const ThreatContact &contact):contact(contact),hp(contact.hp),movement(contact.movement){}
    };
    std::map<CArmy *,Attacker> attackers;
    for(int round=0;round<turns;++round) {
        if(round)for(size_t j=0;j<guards.size();++j)if(hp[j]>0&&guards[j].arrival<round)
            hp[j]=std::min(guards[j].army->GetMaxStrength(),hp[j]+CombatRecovery(guards[j].army));
        auto contacts=EnemyContacts(area->id,round);
        std::vector<CArmy *> order;
        for(const auto &contact:contacts) {
            if(contact.source->id==removedSource)continue;
            PlanningArea(contact.source->id);
            PlanningArea(contact.position->id);
            auto found=attackers.find(contact.army);
            if(found==attackers.end()) {
                Attacker state(contact);
                found=attackers.emplace(contact.army,state).first;
            } else {
                auto &state=found->second;
                if(state.hp<=0||state.withdrawn)continue;
                state.hp=std::min(contact.army->GetMaxStrength(),state.hp+CombatRecovery(contact.army));
                // A unit which fired in wave one cannot also take an independent full-movement route.
                if(state.used)state.movement=TurnMovement(contact.army,state.contact.position);
                else {state.contact=contact;state.movement=contact.movement;state.hp=std::min(state.hp,contact.hp);}
            }
            order.push_back(contact.army);
        }
        auto front=[&](){
            for(size_t j=0;j<guards.size();++j)if(guards[j].arrival<=round&&hp[j]>0)return static_cast<int>(j);
            return -1;
        };
        const int first=front();
        std::map<CArmy *,int> fireOrder;
        for(CArmy *army:order) {
            const auto &state=attackers.at(army);
            if(first>=0&&!state.contact.moveOnly) {
                const auto hit=ForecastCombat(state.contact.source,state.contact.position,army,area,
                    guards[first].army,state.hp,hp[first]);
                fireOrder[army]=hit.damage*100/std::max(1,hit.counter+10);
            }
        }
        std::stable_sort(order.begin(),order.end(),[&](CArmy *a,CArmy *b){
            if(fireOrder[a]!=fireOrder[b])return fireOrder[a]>fireOrder[b];
            const auto &x=attackers.at(a).contact,&y=attackers.at(b).contact;
            return std::make_pair(x.source->id,x.source->GetArmyIdx(a))<std::make_pair(y.source->id,y.source->GetArmyIdx(b));
        });
        long long initial=0;
        for(CArmy *army:order)initial+=ArmyPower(army)*static_cast<long long>(std::max(1,attackers.at(army).movement));
        CArmy *capturer=nullptr;
        std::map<int,int> arrivals;
        for(CArmy *army:order) {
            auto &state=attackers.at(army);const auto &contact=state.contact;
            if(front()<0)break;
            if(contact.moveOnly||state.movement<=0)continue;
            const bool moving=contact.position!=contact.source;
            if(moving) {
                // A projected captured barrier has lost its old defenders; other
                // staging tiles retain their real occupied slots.
                const int occupied=contact.position->country==planningCountry?0:GetAreaOccupiedUnitCount(contact.position);
                const int free=std::max(0,GetAreaUnitCapacity(contact.position->id)-occupied);
                if(arrivals[contact.position->id]>=free){state.movement=0;continue;}
                ++arrivals[contact.position->id];
            }
            while(state.hp>0&&state.movement>0&&!state.withdrawn&&!contact.moveOnly&&front()>=0) {
                const int j=front();CArmy *defender=guards[j].army;
                const auto hit=ForecastCombat(contact.source,contact.position,army,area,defender,state.hp,hp[j]);
                if(hit.damage<=0)break;
                state.used=true;
                // Use the same damage distribution as offensive planning, but protect against a
                // plausible killing roll instead of requiring the attacker to guarantee its kill.
                const int damage=hit.killChance>=0.25?std::max(hit.damage,hp[j]):hit.damage;
                state.hp=std::max(0,state.hp-hit.counter);
                const auto ability=army->basicAbilities;
                if(ability->stackSplashFalloff>0&&!ability->UsesAirstrikeAttack()) {
                    int rank=0;
                    for(size_t k=j+1;k<guards.size();++k)if(guards[k].arrival<=round&&hp[k]>0) {
                        const float falloff=std::max(0.0f,1.0f-(++rank)/ability->stackSplashFalloff);
                        const float water=GetArmyWaterAttackMultiplier(ability,guards[k].army->basicAbilities,area)/
                            GetArmyWaterAttackMultiplier(ability,defender->basicAbilities,area);
                        const int splash=static_cast<int>(hit.damage*falloff*water);
                        hp[k]=std::max(0,hp[k]-splash);
                        if(splash>0&&CanArmyRetreatFrom(area,guards[k].army))hp[k]=0;
                    }
                }
                hp[j]=std::max(0,hp[j]-damage);
                const bool killed=hp[j]==0;
                if(damage>0&&CanArmyRetreatFrom(area,defender))hp[j]=0;
                state.movement=CombatMovementAfterAttack(army,area,state.movement,killed,front()>=0);
                if(killed&&state.hp>0&&front()<0&&contact.occupy&&!ability->UsesAirstrikeAttack()&&
                    ability->stackSplashFalloff<=0&&contact.position->info.sea==area->info.sea)capturer=army;
                if(hit.counter>0&&CanArmyRetreatFrom(contact.position,army))state.withdrawn=true;
                if(capturer)break;
            }
            if(moving&&(state.hp<=0||state.withdrawn||capturer==army))--arrivals[contact.position->id];
            if(capturer)break;
        }
        auto captureMove=[&](Attacker &state,int &left,int &health) {
            const auto &contact=state.contact;CArmy *army=contact.army;
            if(state.hp<=0||state.withdrawn||!contact.occupy)return false;
            CArea *position=contact.position;left=state.movement;health=state.hp;
            // Firing and walking are alternative routes, not interchangeable
            // movement budgets. A unit that fired must stay on its spent route.
            if(!state.used&&contact.capturePosition) {
                position=contact.capturePosition;left=contact.captureMovement;health=contact.captureHp;
            }
            const bool landing=army->IsTransport()&&position==contact.source&&health>army->GetMaxStrength()/2;
            if(!landing&&!g_Scene.CheckAdjacent(position->id,area->id))return false;
            if(!landing&&!position->info.sea&&area->info.sea&&!army->IsNavy()&&
               !army->basicAbilities->CanSailWithoutTransport())left=std::min(left,TurnMovement(army,area));
            left-=landing?1:GetArmyTransitionMovementCost(army,position->id,area->id);
            return health>0&&left>=0;
        };
        if(front()<0&&!capturer)for(CArmy *army:order) {
            auto &state=attackers.at(army);int left=0,health=0;
            if(!captureMove(state,left,health))continue;
            state.movement=left;state.hp=health;capturer=army;break;
        }
        if(capturer) {
            long long remaining=0;
            for(CArmy *army:order) {
                const auto &state=attackers.at(army);
                if(state.hp<=0||state.withdrawn)continue;
                remaining+=ArmyPower(army)*static_cast<long long>(state.hp)*std::max(0,state.movement)/std::max(1,army->hp);
                if(breakthrough&&state.contact.occupy) {
                    // Only the capturing country can continue through its new
                    // occupied tile. Allies cannot share that same breach route.
                    if(army->country!=capturer->country)continue;
                    int left=state.movement,health=state.hp;
                    if(army!=capturer) {
                        if(army->IsTransport()||!captureMove(attackers.at(army),left,health))continue;
                    }
                    if(left>=0)breakthrough->emplace_back(state.contact.source,area,army,left,health,true);
                }
            }
            DefenseForecast result;result.fall=round+1;
            // Delaying occupation by a whole enemy turn is useful even when both
            // assaults use their last movement. Keep that benefit in the risk scale.
            const int urgency=round==0?512:192;
            result.danger=urgency+static_cast<int>(urgency*std::min(initial,remaining)/std::max(1LL,initial));
            return result;
        }
    }
    return {};
}
}

namespace {
std::vector<ThreatContact> ForecastBreachSeeds(CArea *area) {
    struct Seeds {
        PlanningDependency dependency;
        std::vector<ContactState> contacts;
        std::vector<ThreatContact> survivors;
    };
    static std::map<int,Seeds> cache;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){cache.clear();cells=0;epoch=PlanningEpoch();}
    auto compute=[&](){
        std::vector<ThreatContact> survivors;
        ForecastAssault(area,StationedDefense(area),1,-1,&survivors);
        return survivors;
    };
    const auto &contacts=threatContacts[area->id];
    if(contacts.size()>512)return compute();
    auto found=cache.find(area->id);
    if(found==cache.end()) {
        while(!cache.empty()&&(cache.size()>=4096||cells+contacts.size()>131072)) {
            cells-=cache.begin()->second.contacts.size();cache.erase(cache.begin());
        }
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(area->id),std::tuple<>()).first;
    }
    auto &cached=found->second;
    // This runs against the ordinary layer, before final threat notifications.
    // Compare its actual contacts as well as the recorded combat dependencies.
    if(cached.contacts==contacts&&cached.dependency.Valid())return cached.survivors;
    if(cells-cached.contacts.size()+contacts.size()>131072)return compute();
    PlanningReadScope read(cached.dependency);WatchPlanningRules();
    cells-=cached.contacts.size();cached.contacts=contacts;cells+=cached.contacts.size();
    cached.survivors=compute();
    return cached.survivors;
}

int OrdinaryGuardPower(CCountry *country) {
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> stacks;
    static std::multiset<int> powers;
    static int ordinary=120;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    if(fresh) {
        stacks.clear();powers.clear();epoch=PlanningEpoch();
        PlanningReadScope read(rules);WatchPlanningRules();
    }
    bool changed=fresh;
    auto refresh=[&](int id) {
        std::vector<int> values;
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->country==country&&area->info.enable&&(fresh||country->FindArea(id)))
            for(int i=0;i<area->armyCount;++i) {
                CArmy *army=area->GetArmy(i);
                if(army&&army->hp>0&&!army->HasCard(COMMANDER)&&!IsRemote(army)&&!army->IsTransport())
                    values.push_back(ArmyPower(army));
            }
        std::sort(values.begin(),values.end());
        auto found=stacks.find(id);
        if(found!=stacks.end()) {
            if(found->second==values)return;
            for(int value:found->second)powers.erase(powers.find(value));
            stacks.erase(found);
        } else if(values.empty())return;
        for(int value:values)powers.insert(value);
        if(!values.empty())stacks.emplace(id,std::move(values));
        changed=true;
    };
    if(fresh)for(int id:country->areaIdList)refresh(id);
    else for(int id:PlanningChangedAreas())refresh(id);
    if(changed) {
        auto selected=powers.begin();std::advance(selected,powers.size()/3);
        ordinary=powers.empty()?120:std::max(1,*selected);
    }
    return ordinary;
}
}

DefenseForecast AssessDefense(CArea *area,const std::vector<DefenseUnit> &guards,int turns,int removedSource) {
    if(turns<=0)return {};
    std::vector<std::tuple<CArmy *,int,int>> roster;
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,roster};
    auto found=defenseForecastCache.find(key);
    if(found==defenseForecastCache.end()) {
        if(defenseForecastCache.size()>=4096)defenseForecastCache.erase(defenseForecastCache.begin());
        found=defenseForecastCache.emplace(std::piecewise_construct,std::forward_as_tuple(std::move(key)),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();
    cached.value=ForecastAssault(area,guards,turns,removedSource);
    return cached.value;
}

// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns!=1)return true;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    guards.erase(std::remove_if(guards.begin(),guards.end(),[&](const DefenseUnit &guard){
        return std::find(leaving.begin(),leaving.end(),guard.army)!=leaving.end();
    }),guards.end());
    const auto after=AssessDefense(area,guards,turns,removedSource);
    // Do not pin mobile troops merely to reduce the damage of a site which
    // already falls this enemy turn. Complete reinforcement orders reserve them.
    return after.fall==0||before.fall==1||after.danger<=before.danger;
}

bool HigherPriorityDefense(CArea *source,CArea *target) {
    return source&&target&&source!=target&&source->country==target->country&&
        DefenseDeadline(target->country,target->id)==1&&
        GarrisonSiteValue(target->country,target)>GarrisonSiteValue(source->country,source)&&
        AssessDefense(target,StationedDefense(target),1).fall==1;
}

int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns!=1)return 0;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const auto after=AssessDefense(area,guards,turns,removedSource);
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*std::max(0,after.danger-before.danger)/1024);
}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    const auto before = std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]);
    int power=0;for(const auto &guard:guards)power=AddPower(power,ArmyPower(guard.army));
    const auto remaining=AssessDefense(area,guards,DefenseDeadline(area->country,area->id));
    if(remaining.danger>0) {
        defenseNeeds[area->id]=std::max(defenseNeeds[area->id],std::max(1,defenseRequirements[area->id]-power));
        defenseRequirements[area->id]=AddPower(power,defenseNeeds[area->id]);
        defensePriorities[area->id]=static_cast<int>(std::max(AreaObjectiveValue(area->country,area),
            GarrisonSiteValue(area->country,area))*static_cast<long long>(remaining.danger)/1024);
    }
    else {
        // The committed roster already closes the gap. Generic route scoring must
        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats=ThreatLayer{};
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); defenseForecastCache.clear();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
        ordinaryThreats=ThreatLayer{};
        ordinaryThreats.values.resize(count);ordinaryThreats.contacts.resize(count*2);
        ordinaryThreats.armies.resize(count);ordinaryThreats.owners.resize(count*2);
    }
    captureRelief.clear();
    if (fresh || victoryRevision != VictoryPriorityRevision()) {
        victoryRevision = VictoryPriorityRevision();
        for (int id = 0; id < count; ++id) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
        }
    } else {
        std::set<int> values;
        for (int id : PlanningChangedAreas()) {
            values.insert(id);
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) values.insert(incoming);
        }
        for (int id : values) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
        }
    }
    objectivesReady=true;
    std::set<CArmy *> pendingForecasts;
    const bool rosterChanged=fresh||!forecastRosterRules.Valid();
    if(rosterChanged) {
        PlanningReadScope read(forecastRosterRules);WatchPlanningRules();
        for(const auto &entry:PlanningArmies())pendingForecasts.insert(entry.first);
        for(const auto &entry:armyForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:appliedForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:ordinaryThreats.applied)pendingForecasts.insert(entry.first);
    } else pendingForecasts.insert(PlanningChangedArmies().begin(),PlanningChangedArmies().end());
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    auto incoming=[&](CArmy *army) {
        const auto live=PlanningArmies().find(army);
        return live!=PlanningArmies().end()&&IsIncomingEnemy(country,g_Scene.GetArea(live->second));
    };
    for(int layer=0;layer<2;++layer) {
    for(CArmy *army:pendingForecasts) {
        const auto it=appliedForecasts.find(army);
        if(it!=appliedForecasts.end()&&!incoming(army)) {
            RemoveForecast(army,it->second);appliedForecasts.erase(it);
        }
    }
    ordinaryThreats.Swap();
    }
    for(CArmy *army:pendingForecasts)if(!incoming(army)) {
        reachForecasts.erase(army);breachReachForecasts.erase(army);breachArmyForecasts.erase(army);armyForecasts.erase(army);
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-ordinary");
    RefreshLiveIdentities(fresh);
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        CArea *area=g_Scene.GetArea(live->second);ForecastArmy(country,area,area->GetArmyIdx(army));
    }
    ThreatSnapshots ordinaryChanges;
    UpdateThreats(count,ordinaryChanges);
    }
    // Resolve a complete first wave at a blocking stack before projecting through it.
    // The surviving attackers carry their spent movement and lost HP into the rear.
    {
    MAP_TIMING_SCOPE("ai-forecast-seeds");
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->country!=country||area->armyCount<=0||!threats[id].capture)continue;
        const auto survivors=ForecastBreachSeeds(area);
        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
    }
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-breaches");
    pendingForecasts.insert(previousBreaches.begin(),previousBreaches.end());
    for(const auto &entry:breachSeeds)pendingForecasts.insert(entry.first);
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        auto source=g_Scene.GetArea(live->second);
        ForecastArmy(country,source,source->GetArmyIdx(army));
        DirtyForecasts().erase(army);
    }
    ThreatSnapshots previousThreats;
    UpdateThreats(count,previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
    const auto previousNeeds=defenseNeeds, previousPriorities=defensePriorities;
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = defenseDeadlines[id] = pledgedPower[id] = 0;
    }
    for (auto it = campaignPlans.begin(); it != campaignPlans.end();) {
        CCountry *owner = g_GameManager.FindCountry(it->first.c_str());
        if (!owner || owner->defeated) it = campaignPlans.erase(it); else ++it;
    }
    auto &plans = campaignPlans[country->id];
    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        // Defensive objectives are derived again from the next enemy turn.
        // Saved two-turn reservations must not keep a now-safe rear tile alive.
        return plan.kind == 0 || !target || !target->info.enable || plan.expires < Round() ||
               !OffensiveObjective(country, target);
    }), plans.end());
    const int ordinary=OrdinaryGuardPower(country);
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) continue;
        if(!threats[id].capture&&!threats[id].nextCapture)continue;
        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        // Proximity to an attractive enemy raises offensive importance, not the
        // value of holding every ordinary tile along the front.
        if(!valuable)continue;
        auto stationed=StationedDefense(area);
        int deadline=AssessDefense(area,{},1).fall;
        if(deadline==0&&threats[id].nextCapture)deadline=AssessDefense(area,{},2).fall;
        if(deadline==0)continue;
        defenseDeadlines[id]=deadline;
        const auto danger=AssessDefense(area,stationed,deadline);
        int required=0;
        if(danger.fall==0) {
            std::vector<CArmy *> release;
            for(const auto &guard:stationed)release.push_back(guard.army);
            std::stable_sort(release.begin(),release.end(),[](CArmy *a,CArmy *b){return UnitStrategicValue(a)>UnitStrategicValue(b);});
            for(CArmy *army:release) {
                auto reduced=stationed;
                reduced.erase(std::remove_if(reduced.begin(),reduced.end(),[&](const DefenseUnit &g){return g.army==army;}),reduced.end());
                if(AssessDefense(area,reduced,deadline).fall==0)stationed=std::move(reduced);
            }
            for(const auto &guard:stationed)required=AddPower(required,ArmyPower(guard.army));
        } else {
            const int pressure=deadline==1?ExpectedEnemyPower(country,id):FutureEnemyPower(country,id);
            required=std::max(AddPower(AreaStrength(area),ordinary),pressure);
        }
        defenseNeeds[id] = danger.fall?std::max(ordinary,required-AreaStrength(area)):0;
        defenseRequirements[id] = required;
        defensePriorities[id] = static_cast<int>(std::min(8000LL,std::max(importance,GarrisonSiteValue(country,area))*
                static_cast<long long>(danger.danger)/1024));
        plans.push_back({id, 0, Round(), Round() + 1, required});
    }
    for(int id:country->areaIdList) {
        if(previousRequirements[id]!=defenseRequirements[id]||previousDeadlines[id]!=defenseDeadlines[id]||
           previousNeeds[id]!=defenseNeeds[id]||previousPriorities[id]!=defensePriorities[id])PlanningDefenseChanged(id);
        // Reach planning reads the requirement before allocation. Compare like
        // phases, rather than invalidating it when the previous roster is reset.
        if(initialDefenseRequirements[id]!=defenseRequirements[id]||initialDefenseDeadlines[id]!=defenseDeadlines[id])
            PlanningInitialDefenseChanged(id);
        initialDefenseRequirements[id]=defenseRequirements[id];initialDefenseDeadlines[id]=defenseDeadlines[id];
    }
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
        const auto live = liveArmies.find(it->first);
        CArmy *army = live == liveArmies.end() ? nullptr : live->second;
        CArea *target = g_Scene.GetArea(it->second.target);
        if (!army || !army->country || it->second.country != army->country->id ||
            !target || !target->info.enable || it->second.expires < Round() ||
            PlanningArmyArea(army) == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, PlanningArmyArea(army)) ||
            (target->country == army->country && !target->CanContainArmy(army)) ||
            (target->country != army->country && !OffensiveObjective(army->country, target))) {
            it = armyPlans.erase(it); continue;
        }
        if (army->country == country && target->country == country) {
            // Defensive orders are rebuilt from this turn's complete, reachable
            // roster. A saved approach must not keep pulling troops into the rear.
            it=armyPlans.erase(it);continue;
        }
        ++it;
    }
    }
}

bool ReadPlanningObjective(CCountry *country,int area,int &value) {
    // A successful read records the key used by persistent movement decisions.
    if(!objectivesReady||country!=planningCountry||area<0||area>=static_cast<int>(objectiveValues.size()))return false;
    WatchPlanningObjective(area);value=objectiveValues[area];return true;
}

int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
    WatchPlanningThreat(area);
    std::vector<ThreatContact> result;
    const int count=static_cast<int>(areaThreatArmies.size());
    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (const auto &contact : threatContacts[horizon*count+area]) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back({g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
            std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)});
        auto &value=result.back();
        if(std::get<7>(contact)>=0)value.capturePosition=g_Scene.GetArea(std::get<7>(contact));
        value.captureMovement=std::get<8>(contact);value.captureHp=std::get<9>(contact);
    }
    return result;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningTransit(id, country); WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int importance = objectiveValues[id];
    const int concentration = importance >= 2000 ? 100 : importance >= 500 ? 70 : 35;
    return std::min(threat.possible, std::max(threat.likely,
        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
int EnemyPowerAfterCapture(CCountry *country, int id, int captured) {
    CArea *target = g_Scene.GetArea(captured);
    if (!target || country != planningCountry || id < 0 || id >= static_cast<int>(areaThreatArmies.size()))
        return ExpectedEnemyPower(country, id);
    int possible = 0, strongest = 0;
    for (CArmy *army : areaThreatArmies[id]) {
        bool removed = false;
        for (int i = 0; i < target->armyCount; ++i) removed |= target->GetArmy(i) == army;
        if (removed) continue;
        const int power = ArmyPower(army);
        possible = AddPower(possible, power); strongest = std::max(strongest, power);
    }
    const int concentration = g_Scene.GetArea(id)->country != country ? 33 :
        objectiveValues[id] >= 2000 ? 100 : objectiveValues[id] >= 500 ? 70 : 35;
    return strongest + (possible - strongest) * concentration / 100;
}
int CapturedThreatRelief(CCountry *country, int captured) {
    if (country != planningCountry) return 0;
    const auto cached = captureRelief.find(captured);
    if (cached != captureRelief.end()) return cached->second;
    CArea *target = g_Scene.GetArea(captured);
    if (!target) return 0;
    std::set<int> relieved;
    for (int i = 0; i < target->armyCount; ++i) {
        const auto reach = enemyReach.find(target->GetArmy(i));
        if (reach != enemyReach.end()) relieved.insert(reach->second.begin(), reach->second.end());
    }
    int strongest = 0; long long combined = 0;
    for (int id : relieved) {
        CArea *area = g_Scene.GetArea(id);
        if (area->country != country || !threats[id].capture) continue;
        const int before = ExpectedEnemyPower(country, id), after = EnemyPowerAfterCapture(country, id, captured);
        const int saved = static_cast<int>((120 + objectiveValues[id] * 2LL) * std::max(0, before - after) / std::max(1, before));
        strongest = std::max(strongest, saved); combined += saved;
    }
    return captureRelief[captured] = static_cast<int>(std::min(12000LL, strongest + (combined - strongest) / 4));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    // Equal power arguments have the same value within one synchronous evaluation.
    if (country != planningCountry || !area || area->country != country) return 0;
    WatchPlanningDefense(area->id); WatchPlanningObjective(area->id);
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = PlanningArea(g_Scene.GetAdjacentAreaID(area->id, i));
        if (rear) WatchPlanningObjective(rear->id);
        if (rear && rear->country == country && rear->armyCount == 0)
            value = std::max(value, 80 + objectiveValues[rear->id] * 2 / 3);
    }
    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
}
"############], after: r############"    const Contact *FindContact(int key) const {
        const auto found=std::lower_bound(contacts.begin(),contacts.end(),key,
            [](const std::pair<int,Contact> &entry,int id){return entry.first<id;});
        return found!=contacts.end()&&found->first==key?&found->second:nullptr;
    }
    void SetContact(int key,Contact contact) {
        const auto found=std::lower_bound(contacts.begin(),contacts.end(),key,
            [](const std::pair<int,Contact> &entry,int id){return entry.first<id;});
        if(found!=contacts.end()&&found->first==key)found->second=contact;
        else contacts.insert(found,{key,contact});
    }
    int source = -1, budget = -1;
};
struct Contribution { int key, power, likely; bool capture; };
struct ForecastOwner {
    CArmy *army;
    Contribution part;
    ContactState contact;
};
struct ArmyForecast {
    PlanningDependency dependency;
    std::vector<Contribution> contributions;
    std::uint64_t revision=0;
    std::uint64_t appliedRevision[2]{};
};
std::set<CArmy *> &DirtyForecasts() {
    // Forecast dependencies can be destroyed after other translation-unit statics.
    static auto *dirty=new std::set<CArmy *>;
    return *dirty;
}
void ForecastInvalidated(void *army) {
    // Notification order is immaterial; the planner consumes the ordered set.
    DirtyForecasts().insert(static_cast<CArmy *>(army));
}
PlanningDependency forecastRosterRules;
struct AppliedForecast {
    ArmyForecast *forecast=nullptr;
    std::uint64_t revision=0;
    std::vector<Contribution> contributions;
};
std::map<CArmy *, ReachForecast> reachForecasts;
std::map<CArmy *, ReachForecast> breachReachForecasts;
std::map<CArmy *,std::vector<ThreatContact>> breachSeeds;
std::map<CArmy *, ArmyForecast> armyForecasts;
std::map<CArmy *, ArmyForecast> breachArmyForecasts;
std::map<CArmy *, AppliedForecast> appliedForecasts;
std::vector<std::vector<ForecastOwner>> forecastOwners;
std::set<int> changedThreats;
std::uint64_t forecastEpoch = 0;
unsigned int victoryRevision = 0;
bool ordinaryForecastPass=false;
struct ThreatLayer {
    bool ordinary=true;
    std::vector<Threat> values;
    std::vector<std::vector<ContactState>> contacts;
    std::vector<std::vector<CArmy *>> armies;
    std::vector<std::vector<ForecastOwner>> owners;
    std::map<CArmy *,std::vector<int>> reach;
    std::map<CArmy *,AppliedForecast> applied;
    std::set<int> changed;
    void Swap() {
        std::swap(ordinary,ordinaryForecastPass);
        values.swap(threats);contacts.swap(threatContacts);armies.swap(areaThreatArmies);
        owners.swap(forecastOwners);reach.swap(enemyReach);applied.swap(appliedForecasts);
        changed.swap(changedThreats);
    }
};
ThreatLayer ordinaryThreats;

ReachForecast &ReachFor(CArmy *army) {
    return breachSeeds.count(army)?breachReachForecasts[army]:reachForecasts[army];
}

void RemoveForecast(CArmy *army, AppliedForecast &forecast) {
    if(forecast.forecast)forecast.forecast->appliedRevision[ordinaryForecastPass?1:0]=0;
    for (const auto &part : forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key % g_Scene.GetNumAreas());
    }
    enemyReach.erase(army);
}

void ApplyForecast(CArmy *army, ArmyForecast &forecast, ReachForecast &reach) {
    auto &applied=appliedForecasts[army];
    const int layer=ordinaryForecastPass?1:0;
    if(applied.forecast&&applied.forecast!=&forecast)applied.forecast->appliedRevision[layer]=0;
    const int count=g_Scene.GetNumAreas();
    // Both projections are ordered by target. Preserve unchanged contributors
    // and contact rows instead of removing and reinserting the whole footprint.
    size_t next=0;
    for(const auto &part:applied.contributions) {
        while(next<forecast.contributions.size()&&forecast.contributions[next].key<part.key)++next;
        if(next<forecast.contributions.size()&&forecast.contributions[next].key==part.key)continue;
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        if(owner!=owners.end()&&owner->army==army)owners.erase(owner);
        changedThreats.insert(part.key%count);
    }
    auto &reached=enemyReach[army];
    reached.clear();
    auto nextContact=reach.contacts.begin();
    for(const auto &part:forecast.contributions) {
        auto &owners=forecastOwners[part.key];
        const auto owner=std::lower_bound(owners.begin(),owners.end(),army,
            [](const ForecastOwner &entry,CArmy *unit){return std::less<CArmy *>()(entry.army,unit);});
        ContactState contact{army,reach.source,-1,0,0,false,false,-1,0,0};
        // Both sequences are sorted by the same target key.
        while(nextContact!=reach.contacts.end()&&nextContact->first<part.key)++nextContact;
        if(nextContact!=reach.contacts.end()&&nextContact->first==part.key) {
            const auto &value=nextContact->second;
            contact=ContactState{army,reach.source,value.position,value.movement,value.hp,value.occupy,value.moveOnly,
                value.capturePosition,value.captureMovement,value.captureHp};
        }
        ForecastOwner entry{army,part,contact};
        if(owner==owners.end()||owner->army!=army) {
            owners.insert(owner,std::move(entry));changedThreats.insert(part.key%count);
        } else if(owner->contact!=contact||
            std::tie(owner->part.power,owner->part.likely,owner->part.capture)!=
            std::tie(part.power,part.likely,part.capture)) {
            *owner=std::move(entry);changedThreats.insert(part.key%count);
        }
        if(part.key<count)reached.push_back(part.key);
    }
    applied.forecast=&forecast;applied.revision=forecast.revision;applied.contributions=forecast.contributions;
    forecast.appliedRevision[layer]=forecast.revision;
}

int AddPower(int a, int b) { return static_cast<int>(std::min(10000000LL, a + static_cast<long long>(b))); }
int AreaStrength(CArea *area) {
    int result = 0;
    if (area) for (int i = 0; i < area->armyCount; ++i) result = AddPower(result, ArmyPower(area->GetArmy(i)));
    return result;
}
int Round() { return g_GameManager.currentTurnNumMinusOne; }
bool OffensiveObjective(CCountry *country, CArea *area) {
    return IsEnemy(country, area) || (area->armyCount == 0 && area->country != country &&
        !IsFriendly(country, area) && CanCountryOccupyTerritory(country, area->country, IsDiplomacyAiControlled(country)));
}
int Importance(CCountry *country, CArea *area) {
    WatchPlanningObjective(area->id);
    return objectiveValues[area->id];
}
int TurnMovement(CArmy *army, CArea *area) {
    // Expansion reuse reads the unit/source/rules, independently of cash and remote territory.
    if (area->info.sea && !army->IsNavy() && !army->basicAbilities->CanSailWithoutTransport()) {
        ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,
                army->country ? army->country->name : area->country->name);
        return transport ? transport->movement : 1;
    }
    return std::max(0, army->basicAbilities->movement);
}

void ForecastArmy(CCountry *country, CArea *source, int index) {
    CArmy *army = source->GetArmy(index);
    CCountry *owner=army&&army->country?army->country:source->country;
    const int budget=army&&army->basicAbilities?TurnMovement(army,source):0;
    if(!army||!army->basicAbilities||army->hp<=0||budget<=0||
       IsConquestScenarioArmyMovementBlocked(army,source->id)||!owner||owner->defeated||
       !CanCountryInitiateAttack(owner,country,IsDiplomacyAiControlled(owner))) {
        // An immobilized or otherwise ineligible enemy must also withdraw its
        // previous cached contribution, not leave a phantom capture threat.
        auto applied=appliedForecasts.find(army);
        if(applied!=appliedForecasts.end()) {
            RemoveForecast(army,applied->second);appliedForecasts.erase(applied);
        }
        auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end())known->second.dependency.Clear();
        auto breached=breachArmyForecasts.find(army);
        if(breached!=breachArmyForecasts.end())breached->second.dependency.Clear();
        return;
    }
    if(!breachSeeds.count(army)) {
        const auto known=armyForecasts.find(army);
        if(known!=armyForecasts.end()&&known->second.appliedRevision[ordinaryForecastPass?1:0]==known->second.revision&&
           known->second.dependency.Valid())return;
    }
    const int count = g_Scene.GetNumAreas();
    auto &projection = breachSeeds.count(army)?breachArmyForecasts[army]:armyForecasts[army];
    projection.dependency.OnInvalidate(ForecastInvalidated,army);
    auto &reach = ReachFor(army);
    std::vector<ContactState> seedsState;
    const auto seeds=breachSeeds.find(army);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second)
        seedsState.emplace_back(seed.army,seed.source->id,seed.position->id,seed.movement,seed.hp,seed.occupy,seed.moveOnly,
            seed.capturePosition?seed.capturePosition->id:-1,seed.captureMovement,seed.captureHp);
    const bool reusable=projection.dependency.Valid()&&reach.seeds==seedsState;
    const auto applied=appliedForecasts.find(army);
    if(reusable&&applied!=appliedForecasts.end()&&applied->second.forecast==&projection&&applied->second.revision==projection.revision)return;
    if(reusable) { ApplyForecast(army,projection,reach);return; }
    MAP_TIMING_SCOPE("ai-enemy-projection");
    PlanningReadScope projectRead(projection.dependency);
    ++projection.revision;
    projection.contributions.clear();
    PlanningArea(source->id);
    WatchPlanningRules();
    if (reach.source != source->id || reach.budget != budget || reach.seeds!=seedsState || !reach.dependency.Valid()) {
    MAP_TIMING_SCOPE("ai-enemy-reach");
    PlanningReadScope reachRead(reach.dependency);
    WatchPlanningArmyMovement(source->id,index);
    WatchPlanningRules();reach.seeds=std::move(seedsState);
    PlanningMoveContext movement(source->id,index,true);
    reach.targets.clear(); reach.contacts.clear(); reach.source = source->id; reach.budget = budget;
    struct Scratch {
        std::vector<int> remaining,health,targetIndex,contactIndex;
        std::vector<unsigned int> visited,affected,contactSeen;
        unsigned int generation=0;
    };
    static thread_local Scratch storage;
    auto &scratch=storage;
    auto &remaining=scratch.remaining,&health=scratch.health,&targetIndex=scratch.targetIndex;
    auto &visited=scratch.visited,&affected=scratch.affected;
    auto &generation=scratch.generation;
    remaining.resize(count * 4); health.resize(count * 4);
    visited.resize(count * 4, 0); affected.resize(count * 2, 0);
    targetIndex.resize(count*2);
    scratch.contactIndex.resize(count*2);scratch.contactSeen.resize(count*2,0);
    if (++generation == 0) {
        std::fill(visited.begin(), visited.end(), 0);
        std::fill(affected.begin(), affected.end(), 0);
        std::fill(scratch.contactSeen.begin(),scratch.contactSeen.end(),0);generation = 1;
    }
    // Contacts are updated in queue order. Index the temporary rows directly,
    // then restore key order once, before any consumer reads the finished reach.
    auto findContact=[&](int key)->const ReachForecast::Contact * {
        return scratch.contactSeen[key]==generation?&reach.contacts[scratch.contactIndex[key]].second:nullptr;
    };
    auto setContact=[&](int key,ReachForecast::Contact contact) {
        if(scratch.contactSeen[key]==generation) {
            auto &previous=reach.contacts[scratch.contactIndex[key]].second;
            contact.capturePosition=previous.capturePosition;
            contact.captureMovement=previous.captureMovement;
            contact.captureHp=previous.captureHp;
            previous=contact;
        }
        else {
            scratch.contactSeen[key]=generation;scratch.contactIndex[key]=static_cast<int>(reach.contacts.size());
            reach.contacts.emplace_back(key,contact);
        }
    };
    auto setCapture=[&](int key,int position,int movement,int hp,int cost) {
        if(!findContact(key))setContact(key,{position,movement,hp,true,true});
        auto &contact=reach.contacts[scratch.contactIndex[key]].second;
        const int previousCost=contact.capturePosition<0||army->IsTransport()?1:
            GetArmyTransitionMovementCost(army,contact.capturePosition,key%count);
        if(contact.capturePosition<0||movement-cost>contact.captureMovement-previousCost||
           (movement-cost==contact.captureMovement-previousCost&&hp>contact.captureHp)) {
            contact.capturePosition=position;contact.captureMovement=movement;contact.captureHp=hp;
        }
    };
    int horizon = 0;
    auto mark = [&](int id, bool capture) {
        if (id < 0 || id >= count) return;
        CArea *target = g_Scene.GetArea(id);
        WatchPlanningProjection(id);
        if (!target || !target->info.enable || id == source->id) return;
        const int key = horizon * count + id;
        if (affected[key] != generation) {
            affected[key] = generation;
            targetIndex[key]=static_cast<int>(reach.targets.size());
            reach.targets.emplace_back(key,capture);
        } else {
            reach.targets[targetIndex[key]].second |= capture;
        }
    };
    std::priority_queue<std::tuple<int, int, int, int>> pending;
    remaining[source->id] = budget; visited[source->id] = generation;
    health[source->id]=army->hp;
    pending.emplace(0, budget, source->id, 0);
    if(seeds!=breachSeeds.end())for(const auto &seed:seeds->second) {
        const int key=count+seed.position->id;
        if(visited[key]==generation&&remaining[key]>=seed.movement)continue;
        visited[key]=generation;remaining[key]=seed.movement;health[key]=seed.hp;
        pending.emplace(0,seed.movement,seed.position->id,1);
    }
    while (!pending.empty()) {
        int negative, left, current, breached; std::tie(negative, left, current, breached) = pending.top(); pending.pop();
        horizon = -negative;
        if (left != remaining[(horizon * 2 + breached) * count + current]) continue;
        const int projectedHp=health[(horizon*2+breached)*count+current];
        CArea *position = g_Scene.GetArea(current);
        WatchPlanningProjection(current);
        if (current != source->id) mark(current, army->basicAbilities->canOccupy);
        if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
        if (horizon == 0) {
            const int key = (2 + breached) * count + current, restored = TurnMovement(army, position);
            if (visited[key] != generation || remaining[key] < restored) {
                visited[key] = generation; remaining[key] = restored;
                health[key]=std::min(army->GetMaxStrength(),projectedHp+CombatRecovery(army));
                pending.emplace(-1, restored, current, breached);
            }
        }
        if (left <= 0) continue;
        ArmyDef *ability = army->basicAbilities;
        auto canOccupyVacated = [&](CArea *target) {
            return target && target->info.enable && ability->canOccupy &&
                !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                GetAreaUnitCapacity(target->id)>0 && (!target->info.sea ? !army->IsNavy() :
                    army->IsNavy() || army->HasCard(CARRIER) || ability->CanSailWithoutTransport()) &&
                CanCountryOccupyArea(owner,target,IsDiplomacyAiControlled(owner));
        };
        const auto attackRange=army->IsTransport()?std::vector<int>{}:PlanningAttackRange(owner,army,position);
        for(int targetId:attackRange) {
            CArea *target=g_Scene.GetArea(targetId);WatchPlanningProjection(targetId);
            const int key=horizon*count+targetId;
            const bool occupy=canOccupyVacated(target);
            const auto old=findContact(key);
            if(!old||old->moveOnly||old->movement<left||
                (old->movement==left&&GetAreaAttackBonus(position)>GetAreaAttackBonus(g_Scene.GetArea(old->position))))
                setContact(key,{current,left,projectedHp,occupy,false});
            // Combat may advance after killing the last defender without paying entry cost.
            // An empty area has no such attack: it must be reached by a legal movement below.
            if(target->armyCount>0 && canOccupyVacated(target) && position->info.sea==target->info.sea &&
                !ability->UsesAirstrikeAttack() && ability->stackSplashFalloff<=0 &&
                CanCountryInitiateAttack(owner,ResolveDiplomaticAreaTarget(target),IsDiplomacyAiControlled(owner)))
                mark(targetId,true);
        }
        if (army->IsTransport()) {
            float radius = army->GetCombatRadius(owner);
            if (radius <= 0 && ability->targetingMode == ARMY_TARGET_AIRSTRIKE) radius = owner->AirstrikeRadius();
            if (current == source->id && army->hp > army->GetMaxStrength() / 2) {
                for (int id : PlanningRadiusAreas(current, radius)) {
                    CArea *target = g_Scene.GetArea(id);
                    WatchPlanningProjection(id);
                    if (!target || !target->info.enable || id == current) continue;
                    const float distance = g_Scene.GetTwoAreasDistance(current, id);
                    if (distance <= 0 || distance >= radius) continue;
                    // Reserve against landing after the last defender leaves, not only after it has left.
                    if (!target->info.sea && !target->armyDrafting && !target->armyMovingIn && !target->armyMovingToFront &&
                        GetAreaUnitCapacity(id)>0 && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)))
                        { mark(id, true); setCapture(horizon*count+id,current,left,projectedHp,1); }
                }
            }
        } else {
            for(int target:attackRange)mark(target,false);
        }
        for (int next : GetOutgoingAdjacentAreaIDs(&g_Scene,current)) {
            const int entryCost=GetArmyTransitionMovementCost(army,current,next);
            if(entryCost>left)continue;
            CArea *target = g_Scene.GetArea(next);
            WatchPlanningProjection(next);
            const bool vacantCapture = !army->IsTransport() && canOccupyVacated(target);
            int entryBudget=left;
            if(!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                entryBudget=std::min(entryBudget,TurnMovement(army,target));
            // A ranged unit can still occupy after we remove our final guard.
            if (vacantCapture && entryBudget >= entryCost) {
                mark(next, true);
                const int key=horizon*count+next;
                // Movement-only occupation (including ranged units) cannot fight a guard.
                setCapture(key,current,entryBudget,projectedHp,entryCost);
            }
            // Keep the occupation/contact updates above even for a dominated
            // movement route; they are independently used by combat prediction.
            const int key = (horizon * 2 + breached) * count + next;
            if(visited[key]==generation&&remaining[key]>=left-entryCost)continue;
            if (!movement.CanMoveToAdjacent(current,next,entryCost)) continue;
            int available = left;
            if (!position->info.sea && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport())
                available = std::min(available, TurnMovement(army, target));
            const int nextLeft = available - entryCost;
            if (nextLeft < 0 || (visited[key] == generation && remaining[key] >= nextLeft)) continue;
            visited[key] = generation; remaining[key] = nextLeft; health[key]=projectedHp;
            pending.emplace(-horizon, nextLeft, next, breached);
        }
    }
    std::sort(reach.contacts.begin(),reach.contacts.end(),
        [](const std::pair<int,ReachForecast::Contact> &a,const std::pair<int,ReachForecast::Contact> &b){return a.first<b.first;});
    }
    long long totalWeight[2]{};
    std::vector<int> targetWeights(reach.targets.size(),0);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count;
        CArea *area = PlanningArea(id);
        if (area->country == country) {
            int weight = 80 + Importance(country, area) + (area->armyCount == 0 ? 160 : 0);
            if (area->armyCount > 0) {
                CArmy *defender = area->GetArmy(0);
                const auto contact = reach.FindContact(key);
                CArea *position = !contact ? source : g_Scene.GetArea(contact->position);
                const auto battle = ForecastCombat(source, position, army, area, defender, army->hp, defender->hp);
                const long long gain = UnitStrategicValue(defender) * static_cast<long long>(std::min(defender->hp, battle.damage)) / std::max(1, defender->GetMaxStrength());
                const long long loss = UnitStrategicValue(army) * static_cast<long long>(std::min(army->hp, battle.counter)) / std::max(1, army->GetMaxStrength());
                weight += static_cast<int>(std::max(-60LL, std::min(1200LL, (gain - loss) * 3))) + static_cast<int>(battle.killChance * UnitStrategicValue(defender));
            }
            targetWeights[targetIndex] = std::max(20, weight); totalWeight[key / count] += targetWeights[targetIndex];
        }
    }
    const int power = ArmyPower(army);
    for (size_t targetIndex=0;targetIndex<reach.targets.size();++targetIndex) {
        const auto &entry=reach.targets[targetIndex];
        const int key = entry.first;
        const int id = key % count, round = key / count;
        int likely = 0;
        CArea *area = g_Scene.GetArea(id);
        if (area->country == country && totalWeight[round] > 0) {
            const int weight = targetWeights[targetIndex];
            likely = static_cast<int>(power * static_cast<long long>(weight) / totalWeight[round]);
        }
        projection.contributions.push_back({key, power, likely, entry.second});
    }
    std::sort(projection.contributions.begin(),projection.contributions.end(),
        [](const Contribution &a,const Contribution &b){return a.key<b.key;});
    ApplyForecast(army,projection,reach);
}

struct ThreatSnapshot {
    Threat value;
    std::vector<ContactState> contacts, nextContacts;
};
using ThreatSnapshots=std::map<int,ThreatSnapshot>;

void UpdateThreats(int count,ThreatSnapshots &previous) {
    for (int id : changedThreats) {
        auto saved=previous.emplace(id,ThreatSnapshot{});
        if(saved.second) {
            saved.first->second.value=threats[id];
            saved.first->second.contacts=threatContacts[id];
            saved.first->second.nextContacts=threatContacts[count+id];
        }
        threats[id] = Threat{}; areaThreatArmies[id].clear();
        for (int round = 0; round < 2; ++round) {
            const int key = round * count + id;
            std::vector<ContactState> contacts;
            for (const auto &owner : forecastOwners[key]) {
                contacts.push_back(owner.contact);
                const auto &part = owner.part;
                auto &threat = threats[id];
                int &possible = round ? threat.nextPossible : threat.possible;
                int &strongest = round ? threat.nextStrongest : threat.strongest;
                int &likely = round ? threat.nextLikely : threat.likely;
                bool &capture = round ? threat.nextCapture : threat.capture;
                possible = AddPower(possible, part.power);
                strongest = std::max(strongest, part.power);
                likely = AddPower(likely, part.likely); capture |= part.capture;
                if (round == 0) areaThreatArmies[id].push_back(owner.army);
            }
            threatContacts[key] = std::move(contacts);
        }
    }
    changedThreats.clear();
}

void PublishThreatChanges(int count,const ThreatSnapshots &snapshots) {
    for(const auto &saved:snapshots) {
        const int id=saved.first;
        const auto &previous=saved.second.value;
        const auto &next = threats[id];
        // Rebuilt contributions can describe exactly the same threat. Keep all
        // movement, health, occupation and ordering inputs in this comparison.
        if (std::tie(previous.possible,previous.likely,previous.strongest,previous.nextPossible,previous.nextLikely,previous.nextStrongest,previous.capture,previous.nextCapture) !=
            std::tie(next.possible,next.likely,next.strongest,next.nextPossible,next.nextLikely,next.nextStrongest,next.capture,next.nextCapture))
            PlanningThreatChanged(id);
        else if(saved.second.contacts!=threatContacts[id]||saved.second.nextContacts!=threatContacts[count+id])
            PlanningContactsChanged(id);
    }
}
}

int CombatRecovery(CArmy *army) {
    int value=std::max(0,GetArmyAbility(army->level)->turnRecovery);
    if(army->HasCard(COMMANDER)&&army->country)
        value=std::max(value,GetCommanderAbility(army->country->GetCommanderLevel())->armyAbility.turnRecovery);
    return value;
}
int CombatMovementAfterAttack(CArmy *army, CArea *target, int budget, bool killed, bool defendersRemain) {
    const auto ability=army->basicAbilities;
    if(target->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)return 0;
    if(killed&&defendersRemain&&ability->retainMovementOnKill)return budget;
    return std::max(0,budget-std::max(1,ability->attackCost));
}

namespace {
using DefenseKey=std::tuple<int,int,int,std::vector<std::tuple<CArmy *,int,int>>>;
struct CachedDefense {
    PlanningDependency dependency;
    DefenseForecast value;
};
std::map<DefenseKey,CachedDefense> defenseForecastCache;

std::vector<DefenseUnit> StationedDefense(CArea *area) {
    std::vector<DefenseUnit> result;
    for(int i=0;i<area->armyCount;++i)result.emplace_back(area->GetArmy(i));
    return result;
}

DefenseForecast ForecastAssault(CArea *area, std::vector<DefenseUnit> guards, int turns,
                               int removedSource, std::vector<ThreatContact> *breakthrough=nullptr) {
    MAP_TIMING_SCOPE("ai-defense-assault");
    PlanningArea(area->id);
    for (const auto &guard : guards) PlanningArea(PlanningArmyArea(guard.army));
    // Move-in inserts at the front. Later arrivals precede survivors from the
    // earlier wave, while stationary units retain their actual stack order.
    std::reverse(guards.begin(),guards.end());
    std::stable_sort(guards.begin(),guards.end(),[&](const DefenseUnit &a,const DefenseUnit &b){
        if(a.arrival!=b.arrival)return a.arrival>b.arrival;
        const int x=area->GetArmyIdx(a.army),y=area->GetArmyIdx(b.army);
        if((x>=0)!=(y>=0))return x<0;
        return x>=0&&y>=0&&x<y;
    });
    std::vector<int> hp;
    for(const auto &guard:guards)hp.push_back(guard.hp<0?guard.army->hp:guard.hp);
    struct Attacker {
        ThreatContact contact; int hp, movement; bool used=false, withdrawn=false;
        explicit Attacker(const ThreatContact &contact):contact(contact),hp(contact.hp),movement(contact.movement){}
    };
    std::map<CArmy *,Attacker> attackers;
    for(int round=0;round<turns;++round) {
        if(round)for(size_t j=0;j<guards.size();++j)if(hp[j]>0&&guards[j].arrival<round)
            hp[j]=std::min(guards[j].army->GetMaxStrength(),hp[j]+CombatRecovery(guards[j].army));
        auto contacts=EnemyContacts(area->id,round);
        std::vector<CArmy *> order;
        for(const auto &contact:contacts) {
            if(contact.source->id==removedSource)continue;
            PlanningArea(contact.source->id);
            PlanningArea(contact.position->id);
            auto found=attackers.find(contact.army);
            if(found==attackers.end()) {
                Attacker state(contact);
                found=attackers.emplace(contact.army,state).first;
            } else {
                auto &state=found->second;
                if(state.hp<=0||state.withdrawn)continue;
                state.hp=std::min(contact.army->GetMaxStrength(),state.hp+CombatRecovery(contact.army));
                // A unit which fired in wave one cannot also take an independent full-movement route.
                if(state.used)state.movement=TurnMovement(contact.army,state.contact.position);
                else {state.contact=contact;state.movement=contact.movement;state.hp=std::min(state.hp,contact.hp);}
            }
            order.push_back(contact.army);
        }
        auto front=[&](){
            for(size_t j=0;j<guards.size();++j)if(guards[j].arrival<=round&&hp[j]>0)return static_cast<int>(j);
            return -1;
        };
        const int first=front();
        std::map<CArmy *,int> fireOrder;
        for(CArmy *army:order) {
            const auto &state=attackers.at(army);
            if(first>=0&&!state.contact.moveOnly) {
                const auto hit=ForecastCombat(state.contact.source,state.contact.position,army,area,
                    guards[first].army,state.hp,hp[first]);
                fireOrder[army]=hit.damage*100/std::max(1,hit.counter+10);
            }
        }
        std::stable_sort(order.begin(),order.end(),[&](CArmy *a,CArmy *b){
            if(fireOrder[a]!=fireOrder[b])return fireOrder[a]>fireOrder[b];
            const auto &x=attackers.at(a).contact,&y=attackers.at(b).contact;
            return std::make_pair(x.source->id,x.source->GetArmyIdx(a))<std::make_pair(y.source->id,y.source->GetArmyIdx(b));
        });
        long long initial=0;
        for(CArmy *army:order)initial+=ArmyPower(army)*static_cast<long long>(std::max(1,attackers.at(army).movement));
        CArmy *capturer=nullptr;
        std::map<int,int> arrivals;
        for(CArmy *army:order) {
            auto &state=attackers.at(army);const auto &contact=state.contact;
            if(front()<0)break;
            if(contact.moveOnly||state.movement<=0)continue;
            const bool moving=contact.position!=contact.source;
            if(moving) {
                // A projected captured barrier has lost its old defenders; other
                // staging tiles retain their real occupied slots.
                const int occupied=contact.position->country==planningCountry?0:GetAreaOccupiedUnitCount(contact.position);
                const int free=std::max(0,GetAreaUnitCapacity(contact.position->id)-occupied);
                if(arrivals[contact.position->id]>=free){state.movement=0;continue;}
                ++arrivals[contact.position->id];
            }
            while(state.hp>0&&state.movement>0&&!state.withdrawn&&!contact.moveOnly&&front()>=0) {
                const int j=front();CArmy *defender=guards[j].army;
                const auto hit=ForecastCombat(contact.source,contact.position,army,area,defender,state.hp,hp[j]);
                if(hit.damage<=0)break;
                state.used=true;
                // Use the same damage distribution as offensive planning, but protect against a
                // plausible killing roll instead of requiring the attacker to guarantee its kill.
                const int damage=hit.killChance>=0.25?std::max(hit.damage,hp[j]):hit.damage;
                state.hp=std::max(0,state.hp-hit.counter);
                const auto ability=army->basicAbilities;
                if(ability->stackSplashFalloff>0&&!ability->UsesAirstrikeAttack()) {
                    int rank=0;
                    for(size_t k=j+1;k<guards.size();++k)if(guards[k].arrival<=round&&hp[k]>0) {
                        const float falloff=std::max(0.0f,1.0f-(++rank)/ability->stackSplashFalloff);
                        const float water=GetArmyWaterAttackMultiplier(ability,guards[k].army->basicAbilities,area)/
                            GetArmyWaterAttackMultiplier(ability,defender->basicAbilities,area);
                        const int splash=static_cast<int>(hit.damage*falloff*water);
                        hp[k]=std::max(0,hp[k]-splash);
                        if(splash>0&&CanArmyRetreatFrom(area,guards[k].army))hp[k]=0;
                    }
                }
                hp[j]=std::max(0,hp[j]-damage);
                const bool killed=hp[j]==0;
                if(damage>0&&CanArmyRetreatFrom(area,defender))hp[j]=0;
                state.movement=CombatMovementAfterAttack(army,area,state.movement,killed,front()>=0);
                if(killed&&state.hp>0&&front()<0&&contact.occupy&&!ability->UsesAirstrikeAttack()&&
                    ability->stackSplashFalloff<=0&&contact.position->info.sea==area->info.sea)capturer=army;
                if(hit.counter>0&&CanArmyRetreatFrom(contact.position,army))state.withdrawn=true;
                if(capturer)break;
            }
            if(moving&&(state.hp<=0||state.withdrawn||capturer==army))--arrivals[contact.position->id];
            if(capturer)break;
        }
        auto captureMove=[&](Attacker &state,int &left,int &health) {
            const auto &contact=state.contact;CArmy *army=contact.army;
            if(state.hp<=0||state.withdrawn||!contact.occupy)return false;
            CArea *position=contact.position;left=state.movement;health=state.hp;
            // Firing and walking are alternative routes, not interchangeable
            // movement budgets. A unit that fired must stay on its spent route.
            if(!state.used&&contact.capturePosition) {
                position=contact.capturePosition;left=contact.captureMovement;health=contact.captureHp;
            }
            const bool landing=army->IsTransport()&&position==contact.source&&health>army->GetMaxStrength()/2;
            if(!landing&&!g_Scene.CheckAdjacent(position->id,area->id))return false;
            if(!landing&&!position->info.sea&&area->info.sea&&!army->IsNavy()&&
               !army->basicAbilities->CanSailWithoutTransport())left=std::min(left,TurnMovement(army,area));
            left-=landing?1:GetArmyTransitionMovementCost(army,position->id,area->id);
            return health>0&&left>=0;
        };
        if(front()<0&&!capturer)for(CArmy *army:order) {
            auto &state=attackers.at(army);int left=0,health=0;
            if(!captureMove(state,left,health))continue;
            state.movement=left;state.hp=health;capturer=army;break;
        }
        if(capturer) {
            long long remaining=0;
            for(CArmy *army:order) {
                const auto &state=attackers.at(army);
                if(state.hp<=0||state.withdrawn)continue;
                remaining+=ArmyPower(army)*static_cast<long long>(state.hp)*std::max(0,state.movement)/std::max(1,army->hp);
                if(breakthrough&&state.contact.occupy) {
                    // Only the capturing country can continue through its new
                    // occupied tile. Allies cannot share that same breach route.
                    if(army->country!=capturer->country)continue;
                    int left=state.movement,health=state.hp;
                    if(army!=capturer) {
                        if(army->IsTransport()||!captureMove(attackers.at(army),left,health))continue;
                    }
                    if(left>=0)breakthrough->emplace_back(state.contact.source,area,army,left,health,true);
                }
            }
            DefenseForecast result;result.fall=round+1;
            // Delaying occupation by a whole enemy turn is useful even when both
            // assaults use their last movement. Keep that benefit in the risk scale.
            const int urgency=round==0?512:192;
            result.danger=urgency+static_cast<int>(urgency*std::min(initial,remaining)/std::max(1LL,initial));
            return result;
        }
    }
    return {};
}
}

namespace {
std::vector<ThreatContact> ForecastBreachSeeds(CArea *area) {
    struct Seeds {
        PlanningDependency dependency;
        std::vector<ContactState> contacts;
        std::vector<ThreatContact> survivors;
    };
    static std::map<int,Seeds> cache;
    static std::uint64_t epoch=0;
    static size_t cells=0;
    if(epoch!=PlanningEpoch()){cache.clear();cells=0;epoch=PlanningEpoch();}
    auto compute=[&](){
        std::vector<ThreatContact> survivors;
        ForecastAssault(area,StationedDefense(area),1,-1,&survivors);
        return survivors;
    };
    const auto &contacts=threatContacts[area->id];
    if(contacts.size()>512)return compute();
    auto found=cache.find(area->id);
    if(found==cache.end()) {
        while(!cache.empty()&&(cache.size()>=4096||cells+contacts.size()>131072)) {
            cells-=cache.begin()->second.contacts.size();cache.erase(cache.begin());
        }
        found=cache.emplace(std::piecewise_construct,std::forward_as_tuple(area->id),std::tuple<>()).first;
    }
    auto &cached=found->second;
    // This runs against the ordinary layer, before final threat notifications.
    // Compare its actual contacts as well as the recorded combat dependencies.
    if(cached.contacts==contacts&&cached.dependency.Valid())return cached.survivors;
    if(cells-cached.contacts.size()+contacts.size()>131072)return compute();
    PlanningReadScope read(cached.dependency);WatchPlanningRules();
    cells-=cached.contacts.size();cached.contacts=contacts;cells+=cached.contacts.size();
    cached.survivors=compute();
    return cached.survivors;
}

int OrdinaryGuardPower(CCountry *country) {
    static PlanningDependency rules;
    static std::uint64_t epoch=0;
    static std::map<int,std::vector<int>> stacks;
    static std::multiset<int> powers;
    static int ordinary=120;
    const bool fresh=epoch!=PlanningEpoch()||!rules.Valid();
    if(fresh) {
        stacks.clear();powers.clear();epoch=PlanningEpoch();
        PlanningReadScope read(rules);WatchPlanningRules();
    }
    bool changed=fresh;
    auto refresh=[&](int id) {
        std::vector<int> values;
        CArea *area=g_Scene.GetArea(id);
        if(area&&area->country==country&&area->info.enable&&(fresh||country->FindArea(id)))
            for(int i=0;i<area->armyCount;++i) {
                CArmy *army=area->GetArmy(i);
                if(army&&army->hp>0&&!army->HasCard(COMMANDER)&&!IsRemote(army)&&!army->IsTransport())
                    values.push_back(ArmyPower(army));
            }
        std::sort(values.begin(),values.end());
        auto found=stacks.find(id);
        if(found!=stacks.end()) {
            if(found->second==values)return;
            for(int value:found->second)powers.erase(powers.find(value));
            stacks.erase(found);
        } else if(values.empty())return;
        for(int value:values)powers.insert(value);
        if(!values.empty())stacks.emplace(id,std::move(values));
        changed=true;
    };
    if(fresh)for(int id:country->areaIdList)refresh(id);
    else for(int id:PlanningChangedAreas())refresh(id);
    if(changed) {
        auto selected=powers.begin();std::advance(selected,powers.size()/3);
        ordinary=powers.empty()?120:std::max(1,*selected);
    }
    return ordinary;
}
}

DefenseForecast AssessDefense(CArea *area,const std::vector<DefenseUnit> &guards,int turns,int removedSource) {
    if(turns<=0)return {};
    std::vector<std::tuple<CArmy *,int,int>> roster;
    for(const auto &guard:guards)roster.emplace_back(guard.army,guard.arrival,guard.hp);
    DefenseKey key{area->id,turns,removedSource,roster};
    auto found=defenseForecastCache.find(key);
    if(found==defenseForecastCache.end()) {
        if(defenseForecastCache.size()>=4096)defenseForecastCache.erase(defenseForecastCache.begin());
        found=defenseForecastCache.emplace(std::piecewise_construct,std::forward_as_tuple(std::move(key)),std::tuple<>()).first;
    }
    auto &cached=found->second;
    if(cached.dependency.Valid())return cached.value;
    PlanningReadScope read(cached.dependency);
    WatchPlanningRules();
    cached.value=ForecastAssault(area,guards,turns,removedSource);
    return cached.value;
}

// Cached campaign eligibility must retain the deadline and assault dependencies.
bool DefenseAllowsDeparture(CArea *area,const std::vector<CArmy *> &leaving,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns!=1)return true;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    guards.erase(std::remove_if(guards.begin(),guards.end(),[&](const DefenseUnit &guard){
        return std::find(leaving.begin(),leaving.end(),guard.army)!=leaving.end();
    }),guards.end());
    const auto after=AssessDefense(area,guards,turns,removedSource);
    // Do not pin mobile troops merely to reduce the damage of a site which
    // already falls this enemy turn. Complete reinforcement orders reserve them.
    return after.fall==0||before.fall==1||after.danger<=before.danger;
}

bool HigherPriorityDefense(CArea *source,CArea *target) {
    return source&&target&&source!=target&&source->country==target->country&&
        DefenseDeadline(target->country,target->id)==1&&
        GarrisonSiteValue(target->country,target)>GarrisonSiteValue(source->country,source)&&
        AssessDefense(target,StationedDefense(target),1).fall==1;
}

int DefenseDamageRisk(CArea *area,CArmy *army,int remainingHp,int removedSource) {
    const int turns=DefenseDeadline(area->country,area->id);
    if(turns!=1)return 0;
    auto guards=StationedDefense(area);
    const auto before=AssessDefense(area,guards,turns);
    for(auto &guard:guards)if(guard.army==army)guard.hp=remainingHp;
    const auto after=AssessDefense(area,guards,turns,removedSource);
    return static_cast<int>((120+AreaObjectiveValue(area->country,area)*2LL)*std::max(0,after.danger-before.danger)/1024);
}

void RecordDefenseAllocation(CArea *area,const std::vector<DefenseUnit> &guards) {
    const auto before = std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]);
    int power=0;for(const auto &guard:guards)power=AddPower(power,ArmyPower(guard.army));
    const auto remaining=AssessDefense(area,guards,DefenseDeadline(area->country,area->id));
    if(remaining.danger>0) {
        defenseNeeds[area->id]=std::max(defenseNeeds[area->id],std::max(1,defenseRequirements[area->id]-power));
        defenseRequirements[area->id]=AddPower(power,defenseNeeds[area->id]);
        defensePriorities[area->id]=static_cast<int>(std::max(AreaObjectiveValue(area->country,area),
            GarrisonSiteValue(area->country,area))*static_cast<long long>(remaining.danger)/1024);
    }
    else {
        // The committed roster already closes the gap. Generic route scoring must
        // not call another wave of unassigned troops to the same destination.
        defenseRequirements[area->id]=power;defenseNeeds[area->id]=0;defensePriorities[area->id]=0;
    }
    if (before != std::make_tuple(defenseNeeds[area->id],defenseRequirements[area->id],defensePriorities[area->id]))
        PlanningDefenseChanged(area->id);
}

void ResetCampaignPlans() {
    ordinaryForecastPass=false;
    ResetLongCampaigns();
    ResetPlanningState();
    campaignPlans.clear(); planningCountry = nullptr;
    objectivesReady=false;
    ordinaryThreats=ThreatLayer{};
    armyPlans.clear(); liveArmies.clear();liveArmyIdentities.clear();liveIdentityMembers.clear(); pledgedPower.clear(); nextIdentity = 0;
    threats.clear(); defenseNeeds.clear(); defensePriorities.clear(); objectiveValues.clear(); routeCandidates.clear();
    defenseRequirements.clear(); defenseDeadlines.clear(); defenseForecastCache.clear();
    initialDefenseRequirements.clear(); initialDefenseDeadlines.clear();
    areaThreatArmies.clear(); threatContacts.clear();
    enemyReach.clear(); captureRelief.clear();
    appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); breachSeeds.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); forecastOwners.clear(); changedThreats.clear(); forecastEpoch = 0;
    DirtyForecasts().clear();forecastRosterRules.Clear();
    ResetVictoryPriorities();
}

void BeginStrategicPlanning(CCountry *country) {
    MAP_TIMING_SCOPE("ai-forecast");
    BeginPlanningState(country);
    planningCountry = country; objectivesReady=false;routeCandidates.clear();
    std::set<CArmy *> previousBreaches;
    for(const auto &entry:breachSeeds)previousBreaches.insert(entry.first);
    breachSeeds.clear();
    const int count = g_Scene.GetNumAreas();
    RefreshVictoryPriorities(country);
    const bool fresh = forecastEpoch != PlanningEpoch();
    if (fresh) {
        forecastEpoch = PlanningEpoch();
        appliedForecasts.clear(); reachForecasts.clear(); breachReachForecasts.clear(); armyForecasts.clear(); breachArmyForecasts.clear(); changedThreats.clear(); enemyReach.clear();
        forecastOwners.assign(count * 2, {}); threats.assign(count, Threat{});
        threatContacts.assign(count * 2, {});
        areaThreatArmies.assign(count, {}); objectiveValues.assign(count, 0);
        defenseNeeds.assign(count, 0); defensePriorities.assign(count, 0);
        defenseRequirements.assign(count, 0); defenseDeadlines.assign(count,0); pledgedPower.assign(count, 0);
        initialDefenseRequirements.assign(count,0); initialDefenseDeadlines.assign(count,0);
        ordinaryThreats=ThreatLayer{};
        ordinaryThreats.values.resize(count);ordinaryThreats.contacts.resize(count*2);
        ordinaryThreats.armies.resize(count);ordinaryThreats.owners.resize(count*2);
    }
    captureRelief.clear();
    if (fresh || victoryRevision != VictoryPriorityRevision()) {
        victoryRevision = VictoryPriorityRevision();
        for (int id = 0; id < count; ++id) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
        }
    } else {
        std::set<int> values;
        for (int id : PlanningChangedAreas()) {
            values.insert(id);
            for (int incoming : GetIncomingAdjacentAreaIDs(&g_Scene, id)) values.insert(incoming);
        }
        for (int id : values) {
            const int value = AreaObjectiveValue(country, g_Scene.GetArea(id));
            if (objectiveValues[id] != value) { PlanningObjectiveChanged(id); PlanningThreatChanged(id); }
            objectiveValues[id] = value;
        }
    }
    objectivesReady=true;
    std::set<CArmy *> pendingForecasts;
    const bool rosterChanged=fresh||!forecastRosterRules.Valid();
    if(rosterChanged) {
        PlanningReadScope read(forecastRosterRules);WatchPlanningRules();
        for(const auto &entry:PlanningArmies())pendingForecasts.insert(entry.first);
        for(const auto &entry:armyForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:appliedForecasts)pendingForecasts.insert(entry.first);
        for(const auto &entry:ordinaryThreats.applied)pendingForecasts.insert(entry.first);
    } else pendingForecasts.insert(PlanningChangedArmies().begin(),PlanningChangedArmies().end());
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    auto incoming=[&](CArmy *army) {
        const auto live=PlanningArmies().find(army);
        return live!=PlanningArmies().end()&&IsIncomingEnemy(country,g_Scene.GetArea(live->second));
    };
    for(int layer=0;layer<2;++layer) {
    for(CArmy *army:pendingForecasts) {
        const auto it=appliedForecasts.find(army);
        if(it!=appliedForecasts.end()&&!incoming(army)) {
            RemoveForecast(army,it->second);appliedForecasts.erase(it);
        }
    }
    ordinaryThreats.Swap();
    }
    for(CArmy *army:pendingForecasts)if(!incoming(army)) {
        reachForecasts.erase(army);breachReachForecasts.erase(army);breachArmyForecasts.erase(army);armyForecasts.erase(army);
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-ordinary");
    RefreshLiveIdentities(fresh);
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        CArea *area=g_Scene.GetArea(live->second);ForecastArmy(country,area,area->GetArmyIdx(army));
    }
    ThreatSnapshots ordinaryChanges;
    UpdateThreats(count,ordinaryChanges);
    }
    // Resolve a complete first wave at a blocking stack before projecting through it.
    // The surviving attackers carry their spent movement and lost HP into the rear.
    {
    MAP_TIMING_SCOPE("ai-forecast-seeds");
    for(int id:country->areaIdList) {
        CArea *area=g_Scene.GetArea(id);
        if(!area||!area->info.enable||area->country!=country||area->armyCount<=0||!threats[id].capture)continue;
        const auto survivors=ForecastBreachSeeds(area);
        for(const auto &survivor:survivors)if(!survivor.army->IsTransport())breachSeeds[survivor.army].push_back(survivor);
    }
    }
    ordinaryThreats.Swap();
    {
    MAP_TIMING_SCOPE("ai-forecast-breaches");
    pendingForecasts.insert(previousBreaches.begin(),previousBreaches.end());
    for(const auto &entry:breachSeeds)pendingForecasts.insert(entry.first);
    pendingForecasts.insert(DirtyForecasts().begin(),DirtyForecasts().end());DirtyForecasts().clear();
    for(CArmy *army:pendingForecasts) {
        const auto live=PlanningArmies().find(army);if(live==PlanningArmies().end())continue;
        auto source=g_Scene.GetArea(live->second);
        ForecastArmy(country,source,source->GetArmyIdx(army));
        DirtyForecasts().erase(army);
    }
    ThreatSnapshots previousThreats;
    UpdateThreats(count,previousThreats);
    PublishThreatChanges(count,previousThreats);
    }
    {
    MAP_TIMING_SCOPE("ai-forecast-defense");
    const auto previousRequirements=defenseRequirements;
    const auto previousDeadlines=defenseDeadlines;
    const auto previousNeeds=defenseNeeds, previousPriorities=defensePriorities;
    for (int id : country->areaIdList) {
        defenseNeeds[id] = defensePriorities[id] = defenseRequirements[id] = defenseDeadlines[id] = pledgedPower[id] = 0;
    }
    for (auto it = campaignPlans.begin(); it != campaignPlans.end();) {
        CCountry *owner = g_GameManager.FindCountry(it->first.c_str());
        if (!owner || owner->defeated) it = campaignPlans.erase(it); else ++it;
    }
    auto &plans = campaignPlans[country->id];
    plans.erase(std::remove_if(plans.begin(), plans.end(), [&](const Objective &plan) {
        CArea *target = g_Scene.GetArea(plan.area);
        // Defensive objectives are derived again from the next enemy turn.
        // Saved two-turn reservations must not keep a now-safe rear tile alive.
        return plan.kind == 0 || !target || !target->info.enable || plan.expires < Round() ||
               !OffensiveObjective(country, target);
    }), plans.end());
    const int ordinary=OrdinaryGuardPower(country);
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area || !area->info.enable || area->country != country) continue;
        if(!threats[id].capture&&!threats[id].nextCapture)continue;
        const int importance = Importance(country, area);
        const bool valuable=GarrisonSiteValue(country,area)>0;
        // Proximity to an attractive enemy raises offensive importance, not the
        // value of holding every ordinary tile along the front.
        if(!valuable)continue;
        auto stationed=StationedDefense(area);
        int deadline=AssessDefense(area,{},1).fall;
        if(deadline==0&&threats[id].nextCapture)deadline=AssessDefense(area,{},2).fall;
        if(deadline==0)continue;
        defenseDeadlines[id]=deadline;
        const auto danger=AssessDefense(area,stationed,deadline);
        int required=0;
        if(danger.fall==0) {
            std::vector<CArmy *> release;
            for(const auto &guard:stationed)release.push_back(guard.army);
            std::stable_sort(release.begin(),release.end(),[](CArmy *a,CArmy *b){return UnitStrategicValue(a)>UnitStrategicValue(b);});
            for(CArmy *army:release) {
                auto reduced=stationed;
                reduced.erase(std::remove_if(reduced.begin(),reduced.end(),[&](const DefenseUnit &g){return g.army==army;}),reduced.end());
                if(AssessDefense(area,reduced,deadline).fall==0)stationed=std::move(reduced);
            }
            for(const auto &guard:stationed)required=AddPower(required,ArmyPower(guard.army));
        } else {
            const int pressure=deadline==1?ExpectedEnemyPower(country,id):FutureEnemyPower(country,id);
            required=std::max(AddPower(AreaStrength(area),ordinary),pressure);
        }
        defenseNeeds[id] = danger.fall?std::max(ordinary,required-AreaStrength(area)):0;
        defenseRequirements[id] = required;
        defensePriorities[id] = static_cast<int>(std::min(8000LL,std::max(importance,GarrisonSiteValue(country,area))*
                static_cast<long long>(danger.danger)/1024));
        plans.push_back({id, 0, Round(), Round() + 1, required});
    }
    for(int id:country->areaIdList) {
        if(previousRequirements[id]!=defenseRequirements[id]||previousDeadlines[id]!=defenseDeadlines[id]||
           previousNeeds[id]!=defenseNeeds[id]||previousPriorities[id]!=defensePriorities[id])PlanningDefenseChanged(id);
        // Reach planning reads the requirement before allocation. Compare like
        // phases, rather than invalidating it when the previous roster is reset.
        if(initialDefenseRequirements[id]!=defenseRequirements[id]||initialDefenseDeadlines[id]!=defenseDeadlines[id])
            PlanningInitialDefenseChanged(id);
        initialDefenseRequirements[id]=defenseRequirements[id];initialDefenseDeadlines[id]=defenseDeadlines[id];
    }
    for (auto it = armyPlans.begin(); it != armyPlans.end();) {
        const auto live = liveArmies.find(it->first);
        CArmy *army = live == liveArmies.end() ? nullptr : live->second;
        CArea *target = g_Scene.GetArea(it->second.target);
        if (!army || !army->country || it->second.country != army->country->id ||
            !target || !target->info.enable || it->second.expires < Round() ||
            PlanningArmyArea(army) == target->id ||
            IsConquestScenarioArmyMovementBlocked(army, PlanningArmyArea(army)) ||
            (target->country == army->country && !target->CanContainArmy(army)) ||
            (target->country != army->country && !OffensiveObjective(army->country, target))) {
            it = armyPlans.erase(it); continue;
        }
        if (army->country == country && target->country == country) {
            // Defensive orders are rebuilt from this turn's complete, reachable
            // roster. A saved approach must not keep pulling troops into the rear.
            it=armyPlans.erase(it);continue;
        }
        ++it;
    }
    }
}

bool ReadPlanningObjective(CCountry *country,int area,int &value) {
    // A successful read records the key used by persistent movement decisions.
    if(!objectivesReady||country!=planningCountry||area<0||area>=static_cast<int>(objectiveValues.size()))return false;
    WatchPlanningObjective(area);value=objectiveValues[area];return true;
}

int ForecastPower(CCountry *country, int area) {
    WatchPlanningPressure(area);
    return country == planningCountry && area >= 0 && area < static_cast<int>(threats.size()) ? threats[area].possible : 0;
}
std::vector<ThreatContact> EnemyContacts(int area, int horizon) {
    WatchPlanningThreat(area);
    std::vector<ThreatContact> result;
    const int count=static_cast<int>(areaThreatArmies.size());
    if (area < 0 || area >= count || horizon < 0 || horizon > 1) return result;
    for (const auto &contact : threatContacts[horizon*count+area]) {
        if (std::get<2>(contact) < 0) continue;
        result.push_back({g_Scene.GetArea(std::get<1>(contact)),g_Scene.GetArea(std::get<2>(contact)),
            std::get<0>(contact),std::get<3>(contact),std::get<4>(contact),std::get<5>(contact),std::get<6>(contact)});
        auto &value=result.back();
        if(std::get<7>(contact)>=0)value.capturePosition=g_Scene.GetArea(std::get<7>(contact));
        value.captureMovement=std::get<8>(contact);value.captureHp=std::get<9>(contact);
    }
    return result;
}
int NextTurnMovement(CArmy *army, CArea *area) { return TurnMovement(army, area); }
int ExpectedEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningTransit(id, country); WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const Threat &threat = threats[id];
    CArea *area = g_Scene.GetArea(id);
    if (area->country != country)
        return std::min(threat.possible, AddPower(threat.strongest, (threat.possible - threat.strongest) / 3));
    const int importance = objectiveValues[id];
    const int concentration = importance >= 2000 ? 100 : importance >= 500 ? 70 : 35;
    return std::min(threat.possible, std::max(threat.likely,
        threat.strongest + (threat.possible - threat.strongest) * concentration / 100));
}
int FutureEnemyPower(CCountry *country, int id) {
    WatchPlanningPressure(id);
    WatchPlanningObjective(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    const auto &t = threats[id];
    return std::min(t.nextPossible, std::max(t.nextLikely, t.nextStrongest +
        (t.nextPossible - t.nextStrongest) * (objectiveValues[id] >= 2000 ? 75 : 35) / 100));
}
int DefenseDeadline(CCountry *country, int id) {
    WatchPlanningInitialDefense(id);
    if (country != planningCountry || id < 0 || id >= static_cast<int>(threats.size())) return 0;
    return defenseDeadlines[id];
}
int EnemyPowerAfterCapture(CCountry *country, int id, int captured) {
    CArea *target = g_Scene.GetArea(captured);
    if (!target || country != planningCountry || id < 0 || id >= static_cast<int>(areaThreatArmies.size()))
        return ExpectedEnemyPower(country, id);
    int possible = 0, strongest = 0;
    for (CArmy *army : areaThreatArmies[id]) {
        bool removed = false;
        for (int i = 0; i < target->armyCount; ++i) removed |= target->GetArmy(i) == army;
        if (removed) continue;
        const int power = ArmyPower(army);
        possible = AddPower(possible, power); strongest = std::max(strongest, power);
    }
    const int concentration = g_Scene.GetArea(id)->country != country ? 33 :
        objectiveValues[id] >= 2000 ? 100 : objectiveValues[id] >= 500 ? 70 : 35;
    return strongest + (possible - strongest) * concentration / 100;
}
int CapturedThreatRelief(CCountry *country, int captured) {
    if (country != planningCountry) return 0;
    const auto cached = captureRelief.find(captured);
    if (cached != captureRelief.end()) return cached->second;
    CArea *target = g_Scene.GetArea(captured);
    if (!target) return 0;
    std::set<int> relieved;
    for (int i = 0; i < target->armyCount; ++i) {
        const auto reach = enemyReach.find(target->GetArmy(i));
        if (reach != enemyReach.end()) relieved.insert(reach->second.begin(), reach->second.end());
    }
    int strongest = 0; long long combined = 0;
    for (int id : relieved) {
        CArea *area = g_Scene.GetArea(id);
        if (area->country != country || !threats[id].capture) continue;
        const int before = ExpectedEnemyPower(country, id), after = EnemyPowerAfterCapture(country, id, captured);
        const int saved = static_cast<int>((120 + objectiveValues[id] * 2LL) * std::max(0, before - after) / std::max(1, before));
        strongest = std::max(strongest, saved); combined += saved;
    }
    return captureRelief[captured] = static_cast<int>(std::min(12000LL, strongest + (combined - strongest) / 4));
}
int DefenseLossValue(CCountry *country, CArea *area, int remainingPower) {
    // Equal power arguments have the same value within one synchronous evaluation.
    if (country != planningCountry || !area || area->country != country) return 0;
    WatchPlanningDefense(area->id); WatchPlanningObjective(area->id);
    const int required = defenseRequirements[area->id];
    if (required <= 0) return 0;
    int value = 120 + objectiveValues[area->id] * 2;
    for (int i = 0; i < g_Scene.GetNumAdjacentAreas(area->id); ++i) {
        CArea *rear = PlanningArea(g_Scene.GetAdjacentAreaID(area->id, i));
        if (rear) WatchPlanningObjective(rear->id);
        if (rear && rear->country == country && rear->armyCount == 0)
            value = std::max(value, 80 + objectiveValues[rear->id] * 2 / 3);
    }
    return static_cast<int>(value * static_cast<long long>(std::max(0, required - remainingPower)) / required);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/AIRangedSafety.cpp", before: &[r############"void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
    if (!country) return;
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    static thread_local std::vector<int> remaining;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    remaining.resize(count); visited.resize(count, 0);
    std::vector<int> sources;
    const auto vacatedThreats=vacated&&reusePlanning?EnemyContacts(vacated->id):std::vector<ThreatContact>{};
    if (vacated) {
        for(const auto &entry:vacatedThreats)sources.push_back(entry.source->id);
        const auto affected = contacts.find(vacated->id);
        if (affected != contacts.end()) for (const auto &entry : affected->second)
            sources.push_back(entry.source->id);
        std::sort(sources.begin(), sources.end());
        sources.erase(std::unique(sources.begin(), sources.end()), sources.end());
    } else {
        for (int id = 0; id < count; ++id) if (known(id)) sources.push_back(id);
    }
    for (int id : sources) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) continue;
            if (vacated) {
                const auto affected = contacts.find(vacated->id);
                const bool movementThreat=std::any_of(vacatedThreats.begin(),vacatedThreats.end(),
                    [&](const ThreatContact &entry){return entry.army==army;});
                if (!movementThreat&&(affected == contacts.end() || std::none_of(affected->second.begin(), affected->second.end(),
                    [&](const Contact &entry) { return entry.army == army; }))) continue;
            }
            const auto ability = army->basicAbilities;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
            if (budget <= 0) continue;
            if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
            visited[id] = generation; remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int next : PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
                    if (entry == best.end() || entry->second.movement < left ||
                        (entry->second.movement == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(entry->second.position)))
                        best[next] = {source, position, army, left};
                }
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = CanPlanMoveTo(current, next, index, id);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyTerritory(owner, target->country, IsDiplomacyAiControlled(owner)) &&
                            (target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() || army->HasCard(CARRIER) : !army->IsNavy());
                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
                if (vacated && result.find(entry.first) == result.end()) {
                    if (reusePlanning && !contacts.count(entry.first)) for (const auto &contact : EnemyContacts(entry.first))
                        if(!contact.moveOnly)contacts[entry.first].push_back({contact.source, contact.position, contact.army, contact.movement,contact.hp});
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
                auto &list = result[entry.first];
                auto old = std::find_if(list.begin(), list.end(), [&](const Contact &c) { return c.army == army; });
                if (old == list.end()) list.push_back(entry.second); else *old = entry.second;
            }
        }
    }
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        if (!contacts.count(area)) for (const auto &entry : EnemyContacts(area))
            if(!entry.moveOnly)contacts[area].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    const auto source = positions.find(departing);
    if (source != positions.end() && source->second->id != area && source->second->armyCount == 1 &&
        !source->second->armyDrafting && !source->second->armyMovingIn && !source->second->armyMovingToFront) {
        CArea *vacated = source->second;
        if (reusePlanning && !contacts.count(vacated->id)) for (const auto &entry : EnemyContacts(vacated->id))
            if(!entry.moveOnly)contacts[vacated->id].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected = vacatedContacts.emplace(vacated->id, decltype(contacts){}).first;
            Build(vacated, projected->second);
        }
        if (projected->second.find(area) != projected->second.end()) snapshot = &projected->second;
    }
    static const std::vector<Contact> empty;
    const auto found = snapshot->find(area);
    return found == snapshot->end() ? empty : found->second;
}

int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    // The same stack/contact simulation also protects wounded valuable units.
    if (!position || !remote || !remote->basicAbilities || remote->hp <= 0) return 0;
    const auto key = std::make_tuple(position, remote, front, departing, eliminated, arriving);
    const auto cached = damageCache.find(key);
    if (cached != damageCache.end()) return cached->second;
    std::vector<CArmy *> stack;
    if (front && front != departing) stack.push_back(front);
    if(arriving&&arriving!=front&&arriving!=departing&&position->GetArmyIdx(arriving)<0)stack.push_back(arriving);
    // A moved unit arrives at the front; merely joining a friendly stack is not protection.
    if (position->GetArmyIdx(remote) < 0 && remote != front && remote != arriving) stack.push_back(remote);
    for (int i = 0; i < position->armyCount; ++i) {
        CArmy *unit = position->GetArmy(i);
        if (unit && unit->hp > 0 && unit != front && unit != departing) stack.push_back(unit);
        if (unit == remote) break;
    }
    auto victim = std::find(stack.begin(), stack.end(), remote);
    if (victim == stack.end()) return 0;
    stack.erase(victim + 1, stack.end());
    std::vector<int> hp;
    for (auto unit : stack) hp.push_back(unit->hp);
    CArmy *moving = arriving&&position->GetArmyIdx(arriving)<0 ? arriving : position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    auto threats = Contacts(position->id, moving ? moving : departing);
    std::map<CArmy *, int> damageOrder;
    for (const auto &enemy : threats) damageOrder[enemy.army] =
        ForecastCombat(enemy.source, enemy.position, enemy.army, position, remote, enemy.hp<0?enemy.army->hp:enemy.hp, remote->hp).damage;
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return damageOrder[a.army] > damageOrder[b.army];
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
        if (enemy.army == eliminated) continue;
        int enemyHp = enemy.hp<0?enemy.army->hp:enemy.hp, movement = enemy.movement;
        while (movement > 0 && enemyHp > 0 && hp.back() > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = ForecastCombat(enemy.source, enemy.position, enemy.army, position,
                                                stack[first], enemyHp, hp[first]);
            const bool killed = forecast.damage >= hp[first];
            hp[first] -= forecast.damage; enemyHp -= forecast.counter;
            const auto ability = enemy.army->basicAbilities;
            if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i) {
                const float water=GetArmyWaterAttackMultiplier(ability,stack[i]->basicAbilities,position)/
                    GetArmyWaterAttackMultiplier(ability,stack[first]->basicAbilities,position);
                const int splash=static_cast<int>(forecast.damage*std::max(0.0f,1.0f-(i-first)/ability->stackSplashFalloff)*water);
                hp[i]-=splash;
                if(stack[i]!=remote&&splash>0&&CanArmyRetreatFrom(position,stack[i]))hp[i]=0;
            }
            if(stack[first]!=remote&&forecast.damage>0&&CanArmyRetreatFrom(position,stack[first]))hp[first]=0;
            const bool freeKill = killed && first + 1 < hp.size() && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if(position->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)movement=0;
            else if (!freeKill) movement -= std::max(1, ability->attackCost);
            if(forecast.counter>0&&CanArmyRetreatFrom(enemy.position,enemy.army))break;
        }
        if (hp.back() <= 0) break;
    }
    const int damage = std::min(remote->hp, std::max(0, remote->hp - hp.back()));
    if (damageCache.size() < 8192) damageCache[key] = damage;
    return damage;
}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    const int damage = Damage(position, remote, front, departing, eliminated, arriving);
    if (!damage) return 0;
    const long long value = UnitStrategicValue(remote);
    return static_cast<int>(std::min(1000000LL, value * damage / std::max(1, remote->GetMaxStrength()) +
        value * damage / std::max(1, remote->hp) + (damage >= remote->hp ? value : 0)));
}

int RangedSafety::DepartureValue(CArea *source, CArmy *army) {
    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}

CArmy *RangedSafety::BestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
    if(!position||position->country!=remote->country)return nullptr;
    CArmy *best=nullptr;int damage=Damage(position,remote,remote,nullptr,eliminated);
    for(int i=0;i<position->armyCount;++i){auto guard=position->GetArmy(i);
        if(!guard||guard==remote||guard->hp<=0||guard->country!=remote->country||IsRemote(guard)||guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        int protectedDamage=Damage(position,remote,guard,nullptr,eliminated);
        if(protectedDamage<damage){damage=protectedDamage;best=guard;}
    }
    return best;
}

CArmy *RangedSafety::FormationScreen(CArea *position, CArmy *incoming) {
    if(!position||position->country!=country)return nullptr;
    auto risk=[&](CArmy *front) {
        long long total=0;
        if(incoming&&position->GetArmyIdx(incoming)<0)
            total+=Risk(position,incoming,front,nullptr,nullptr,incoming);
        for(int i=0;i<position->armyCount;++i) {
            CArmy *unit=position->GetArmy(i);
            if(IsRemote(unit)||NeedsRecovery(unit))total+=Risk(position,unit,front,nullptr,nullptr,incoming);
        }
        return total;
    };
    long long least=risk(incoming);
    CArmy *best=nullptr;
    for(int i=0;i<position->armyCount;++i) {
        CArmy *guard=position->GetArmy(i);
        if(!guard||guard==incoming||guard->hp<=0||guard->country!=country||IsRemote(guard)||
           guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        const long long next=risk(guard);
        if(next<least){least=next;best=guard;}
    }
    return best;
}

int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI executes this exact formation before dispatching another order.
    CArmy *screen=FormationScreen(position,incoming);
    return Damage(position,incoming,screen?screen:incoming,nullptr,nullptr,incoming);
}

int RangedSafety::MoveValue(CArea *source, CArea *target, CArmy *army) {
    int value = 0;
    if (IsRemote(army)) {
        CArmy *screen=FormationScreen(target,army);
        value += Risk(source, army) - Risk(target, army,screen?screen:army);
    }
    if (target->country == country && !IsRemote(army) && !army->IsTransport()) {
        for (int i = 0; i < target->armyCount; ++i) {
            CArmy *remote = target->GetArmy(i);
            if (IsRemote(remote)) value += Risk(target, remote) - Risk(target, remote, army);
        }
    }
    return std::max(-1000000, std::min(1000000, value * 6));
}
"############], after: r############"void RangedSafety::Build(CArea *vacated, std::map<int, std::vector<Contact>> &result) {
    if (!country) return;
    const int count = g_Scene.GetNumAreas();
    auto known = [&](int id) { return id >= 0 && id < count && (visible.empty() || visible[id]); };
    static thread_local std::vector<int> remaining;
    static thread_local std::vector<unsigned int> visited;
    static thread_local unsigned int generation = 0;
    remaining.resize(count); visited.resize(count, 0);
    std::vector<int> sources;
    const auto vacatedThreats=vacated&&reusePlanning?EnemyContacts(vacated->id):std::vector<ThreatContact>{};
    if (vacated) {
        for(const auto &entry:vacatedThreats)sources.push_back(entry.source->id);
        const auto affected = contacts.find(vacated->id);
        if (affected != contacts.end()) for (const auto &entry : affected->second)
            sources.push_back(entry.source->id);
        std::sort(sources.begin(), sources.end());
        sources.erase(std::unique(sources.begin(), sources.end()), sources.end());
    } else {
        for (int id = 0; id < count; ++id) if (known(id)) sources.push_back(id);
    }
    for (int id : sources) {
        CArea *source = g_Scene.GetArea(id);
        if (!known(id) || !source || !source->info.enable || !IsIncomingEnemy(country, source)) continue;
        for (int index = 0; index < source->armyCount; ++index) {
            CArmy *army = source->GetArmy(index);
            if (!army || !army->basicAbilities || army->hp <= 0 || army->IsTransport()) continue;
            if (vacated) {
                const auto affected = contacts.find(vacated->id);
                const bool movementThreat=std::any_of(vacatedThreats.begin(),vacatedThreats.end(),
                    [&](const ThreatContact &entry){return entry.army==army;});
                if (!movementThreat&&(affected == contacts.end() || std::none_of(affected->second.begin(), affected->second.end(),
                    [&](const Contact &entry) { return entry.army == army; }))) continue;
            }
            const auto ability = army->basicAbilities;
            if (IsConquestScenarioArmyMovementBlocked(army, id)) continue;
            const int budget = NextTurnMovement(army, source);
            if (budget <= 0) continue;
            if (++generation == 0) { std::fill(visited.begin(), visited.end(), 0); generation = 1; }
            visited[id] = generation; remaining[id] = budget;
            std::priority_queue<std::pair<int, int>> pending;
            pending.push({budget, id});
            std::map<int, Contact> best;
            while (!pending.empty()) {
                const int left = pending.top().first, current = pending.top().second; pending.pop();
                if (left != remaining[current] || left <= 0) continue;
                CArea *position = g_Scene.GetArea(current);
                if (IsConquestScenarioArmyMovementBlocked(army, current)) continue;
                for (int next : PlanningAttackRange(army->country, army, position)) {
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    auto entry = best.find(next);
                    if (entry == best.end() || entry->second.movement < left ||
                        (entry->second.movement == left && GetAreaAttackBonus(position) > GetAreaAttackBonus(entry->second.position)))
                        best[next] = {source, position, army, left};
                }
                for (int n = 0; n < g_Scene.GetNumAdjacentAreas(current); ++n) {
                    const int next = g_Scene.GetAdjacentAreaID(current, n);
                    CArea *target = g_Scene.GetArea(next);
                    if (!known(next) || !target || !target->info.enable) continue;
                    // Match the runtime path's transport stop and directed movement contract.
                    if (current != id && target->info.sea && !army->IsNavy() && !ability->CanSailWithoutTransport()) continue;
                    bool movable = CanPlanMoveTo(current, next, index, id);
                    if (target == vacated) {
                        CCountry *owner = army->country ? army->country : source->country;
                        movable = ability->canOccupy && owner && CanCountryOccupyArea(owner, target, IsDiplomacyAiControlled(owner)) &&
                            (target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() || army->HasCard(CARRIER) : !army->IsNavy());
                    }
                    if (!movable) continue;
                    const int available = left - GetArmyTransitionMovementCost(army, current, next);
                    if (available <= 0 || (visited[next] == generation && remaining[next] >= available)) continue;
                    visited[next] = generation; remaining[next] = available;
                    const bool through = target->info.sea ? army->IsNavy() || ability->CanSailWithoutTransport() :
                        target->country == source->country || target->armyCount == 0 || target == vacated;
                    if (through) pending.push({available, next});
                }
            }
            for (const auto &entry : best) {
                if (vacated && result.find(entry.first) == result.end()) {
                    if (reusePlanning && !contacts.count(entry.first)) for (const auto &contact : EnemyContacts(entry.first))
                        if(!contact.moveOnly)contacts[entry.first].push_back({contact.source, contact.position, contact.army, contact.movement,contact.hp});
                    const auto original = contacts.find(entry.first);
                    if (original != contacts.end()) result.emplace(entry.first, original->second);
                }
                auto &list = result[entry.first];
                auto old = std::find_if(list.begin(), list.end(), [&](const Contact &c) { return c.army == army; });
                if (old == list.end()) list.push_back(entry.second); else *old = entry.second;
            }
        }
    }
}

const std::vector<RangedSafety::Contact> &RangedSafety::Contacts(int area, CArmy *departing) {
    if (reusePlanning) {
        if (!contacts.count(area)) for (const auto &entry : EnemyContacts(area))
            if(!entry.moveOnly)contacts[area].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
    } else if (!built) { built = true; Build(nullptr, contacts); }
    auto *snapshot = &contacts;
    const auto source = positions.find(departing);
    if (source != positions.end() && source->second->id != area && source->second->armyCount == 1 &&
        !source->second->armyDrafting && !source->second->armyMovingIn && !source->second->armyMovingToFront) {
        CArea *vacated = source->second;
        if (reusePlanning && !contacts.count(vacated->id)) for (const auto &entry : EnemyContacts(vacated->id))
            if(!entry.moveOnly)contacts[vacated->id].push_back({entry.source, entry.position, entry.army, entry.movement,entry.hp});
        auto projected = vacatedContacts.find(vacated->id);
        if (projected == vacatedContacts.end()) {
            projected = vacatedContacts.emplace(vacated->id, decltype(contacts){}).first;
            Build(vacated, projected->second);
        }
        if (projected->second.find(area) != projected->second.end()) snapshot = &projected->second;
    }
    static const std::vector<Contact> empty;
    const auto found = snapshot->find(area);
    return found == snapshot->end() ? empty : found->second;
}

int RangedSafety::Damage(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    // The same stack/contact simulation also protects wounded valuable units.
    if (!position || !remote || !remote->basicAbilities || remote->hp <= 0) return 0;
    const auto key = std::make_tuple(position, remote, front, departing, eliminated, arriving);
    const auto cached = damageCache.find(key);
    if (cached != damageCache.end()) return cached->second;
    std::vector<CArmy *> stack;
    if (front && front != departing) stack.push_back(front);
    if(arriving&&arriving!=front&&arriving!=departing&&position->GetArmyIdx(arriving)<0)stack.push_back(arriving);
    // A moved unit arrives at the front; merely joining a friendly stack is not protection.
    if (position->GetArmyIdx(remote) < 0 && remote != front && remote != arriving) stack.push_back(remote);
    for (int i = 0; i < position->armyCount; ++i) {
        CArmy *unit = position->GetArmy(i);
        if (unit && unit->hp > 0 && unit != front && unit != departing) stack.push_back(unit);
        if (unit == remote) break;
    }
    auto victim = std::find(stack.begin(), stack.end(), remote);
    if (victim == stack.end()) return 0;
    stack.erase(victim + 1, stack.end());
    std::vector<int> hp;
    for (auto unit : stack) hp.push_back(unit->hp);
    CArmy *moving = arriving&&position->GetArmyIdx(arriving)<0 ? arriving : position->GetArmyIdx(remote) < 0 ? remote :
        front && position->GetArmyIdx(front) < 0 ? front : nullptr;
    auto threats = Contacts(position->id, moving ? moving : departing);
    std::map<CArmy *, int> damageOrder;
    for (const auto &enemy : threats) damageOrder[enemy.army] =
        ForecastCombat(enemy.source, enemy.position, enemy.army, position, remote, enemy.hp<0?enemy.army->hp:enemy.hp, remote->hp).damage;
    std::stable_sort(threats.begin(), threats.end(), [&](const Contact &a, const Contact &b) {
        return damageOrder[a.army] > damageOrder[b.army];
    });
    size_t first = 0;
    for (const auto &enemy : threats) {
        if (enemy.army == eliminated) continue;
        int enemyHp = enemy.hp<0?enemy.army->hp:enemy.hp, movement = enemy.movement;
        while (movement > 0 && enemyHp > 0 && hp.back() > 0) {
            while (first < hp.size() && hp[first] <= 0) ++first;
            if (first == hp.size()) break;
            const auto forecast = ForecastCombat(enemy.source, enemy.position, enemy.army, position,
                                                stack[first], enemyHp, hp[first]);
            const bool killed = forecast.damage >= hp[first];
            hp[first] -= forecast.damage; enemyHp -= forecast.counter;
            const auto ability = enemy.army->basicAbilities;
            if (!ability->UsesAirstrikeAttack() && ability->stackSplashFalloff > 0) for (size_t i = first + 1; i < hp.size(); ++i) {
                const float water=GetArmyWaterAttackMultiplier(ability,stack[i]->basicAbilities,position)/
                    GetArmyWaterAttackMultiplier(ability,stack[first]->basicAbilities,position);
                const int splash=static_cast<int>(forecast.damage*std::max(0.0f,1.0f-(i-first)/ability->stackSplashFalloff)*water);
                hp[i]-=splash;
                if(stack[i]!=remote&&splash>0&&CanArmyRetreatFrom(position,stack[i]))hp[i]=0;
            }
            if(stack[first]!=remote&&forecast.damage>0&&CanArmyRetreatFrom(position,stack[first]))hp[first]=0;
            const bool freeKill = killed && first + 1 < hp.size() && ability->retainMovementOnKill && ability->stackSplashFalloff <= 0 &&
                !(position->installationType == ENTRENCHMENT && ability->entrenchmentStopsMovement);
            if(position->installationType==ENTRENCHMENT&&ability->entrenchmentStopsMovement)movement=0;
            else if (!freeKill) movement -= std::max(1, ability->attackCost);
            if(forecast.counter>0&&CanArmyRetreatFrom(enemy.position,enemy.army))break;
        }
        if (hp.back() <= 0) break;
    }
    const int damage = std::min(remote->hp, std::max(0, remote->hp - hp.back()));
    if (damageCache.size() < 8192) damageCache[key] = damage;
    return damage;
}

int RangedSafety::Risk(CArea *position, CArmy *remote, CArmy *front, CArmy *departing, CArmy *eliminated, CArmy *arriving) {
    const int damage = Damage(position, remote, front, departing, eliminated, arriving);
    if (!damage) return 0;
    const long long value = UnitStrategicValue(remote);
    return static_cast<int>(std::min(1000000LL, value * damage / std::max(1, remote->GetMaxStrength()) +
        value * damage / std::max(1, remote->hp) + (damage >= remote->hp ? value : 0)));
}

int RangedSafety::DepartureValue(CArea *source, CArmy *army) {
    int loss = 0;
    for (int i = 0; i < source->armyCount; ++i) {
        CArmy *remote = source->GetArmy(i);
        if (remote == army || !IsRemote(remote)) continue;
        loss += std::max(0, Risk(source, remote, nullptr, army) - Risk(source, remote));
    }
    return std::min(1000000, loss * 6);
}

CArmy *RangedSafety::BestScreen(CArea *position,CArmy *remote,CArmy *eliminated) {
    if(!position||position->country!=remote->country)return nullptr;
    CArmy *best=nullptr;int damage=Damage(position,remote,remote,nullptr,eliminated);
    for(int i=0;i<position->armyCount;++i){auto guard=position->GetArmy(i);
        if(!guard||guard==remote||guard->hp<=0||guard->country!=remote->country||IsRemote(guard)||guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        int protectedDamage=Damage(position,remote,guard,nullptr,eliminated);
        if(protectedDamage<damage){damage=protectedDamage;best=guard;}
    }
    return best;
}

CArmy *RangedSafety::FormationScreen(CArea *position, CArmy *incoming) {
    if(!position||position->country!=country)return nullptr;
    auto risk=[&](CArmy *front) {
        long long total=0;
        if(incoming&&position->GetArmyIdx(incoming)<0)
            total+=Risk(position,incoming,front,nullptr,nullptr,incoming);
        for(int i=0;i<position->armyCount;++i) {
            CArmy *unit=position->GetArmy(i);
            if(IsRemote(unit)||NeedsRecovery(unit))total+=Risk(position,unit,front,nullptr,nullptr,incoming);
        }
        return total;
    };
    long long least=risk(incoming);
    CArmy *best=nullptr;
    for(int i=0;i<position->armyCount;++i) {
        CArmy *guard=position->GetArmy(i);
        if(!guard||guard==incoming||guard->hp<=0||guard->country!=country||IsRemote(guard)||
           guard->IsTransport()||guard->HasCard(COMMANDER))continue;
        const long long next=risk(guard);
        if(next<least){least=next;best=guard;}
    }
    return best;
}

int RangedSafety::ArrivalDamage(CArea *position, CArmy *incoming) {
    // Existing defenders can be moved to the front without spending movement.
    // Local AI executes this exact formation before dispatching another order.
    CArmy *screen=FormationScreen(position,incoming);
    return Damage(position,incoming,screen?screen:incoming,nullptr,nullptr,incoming);
}

int RangedSafety::MoveValue(CArea *source, CArea *target, CArmy *army) {
    int value = 0;
    if (IsRemote(army)) {
        CArmy *screen=FormationScreen(target,army);
        value += Risk(source, army) - Risk(target, army,screen?screen:army);
    }
    if (target->country == country && !IsRemote(army) && !army->IsTransport()) {
        for (int i = 0; i < target->armyCount; ++i) {
            CArmy *remote = target->GetArmy(i);
            if (IsRemote(remote)) value += Risk(target, remote) - Risk(target, remote, army);
        }
    }
    return std::max(-1000000, std::min(1000000, value * 6));
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/ai/CActionAssistUnits.cpp", before: &[r############"AIStrategy::PlanningMoveContext::PlanningMoveContext(int armyArea,int armyIndex,bool futureTurn)
    : reader(CurrentPlanningReader()), source(g_Scene.GetArea(armyArea)), future(futureTurn), sourceId(armyArea) {
    if(reader) {
        reader->WatchRules();
        if(future)reader->WatchArmyMovement(armyArea,armyIndex);
        else if(armyArea>=0)reader->Watch(armyArea*3);
    }
    if(!source||!source->country||!source->info.enable||armyIndex<0||armyIndex>=source->armyCount)return;
    army=source->GetArmy(armyIndex);
    if(!army||!army->basicAbilities)return;
    attacker=army->country?army->country:source->country;
    navy=army->IsNavy();sailor=army->basicAbilities->CanSailWithoutTransport();
    aiTransport=(source->country->ai||attacker->ai)&&army->IsTransport();
    diplomacy=IsDiplomacyEnabled();aiControlled=IsDiplomacyAiControlled(attacker);
    budget=future?army->basicAbilities->movement:army->movement;
    ready=true;
}

bool AIStrategy::PlanningMoveContext::CanMoveTo(int from,int target) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,GetArmyTransitionMovementCost(army,from,target));
}

bool AIStrategy::PlanningMoveContext::CanMoveToAdjacent(int from,int target,int entryCost) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,entryCost);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost) {
    if(reader)reader->WatchTransit(target,source->country);
    CArea *targetArea=g_Scene.GetArea(target);
    if(!targetArea||!targetArea->info.enable)return false;
    if(reader) {
        reader->WatchTransit(from,attacker);
        if(attacker!=source->country)reader->WatchTransit(target,attacker);
    }
    CCountry *targetOccupant=ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    if (diplomacy) {
        if (targetArea->country != nullptr && targetArea->country != attacker &&
            !CanCountryOccupyTerritory(attacker, targetArea->country,aiControlled)) {
            return false;
        }
    } else if (source->country->ai && CActionAssist::Instance()->getAlliance(sourceId,target,ALLY) &&
               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea) {
        return false;
    }
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
        if(!seaBudgetReady) {
            ArmyDef *transport=CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,attacker->name);
            seaBudget=transport?transport->movement:1;seaBudgetReady=true;
        }
        available=seaBudget;
    }
    if(available<entryCost)return false;
    if(aiTransport&&targetArea->country!=attacker)return false;
    return future?PlanningCanContainArmy(targetArea,army):targetArea->CanContainArmy(army);
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    AIStrategy::PlanningMoveContext context(ArmyAreaID,ArmyIndex,futureTurn);
    return context.CanMoveTo(StartAreaID,TargetAreaID);
}

bool CActionAssist::aiCheckMoveable(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    // Runtime path searches share the same predicate through one movement context.
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, false);
}

bool AIStrategy::CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, true);
}
"############], after: r############"AIStrategy::PlanningMoveContext::PlanningMoveContext(int armyArea,int armyIndex,bool futureTurn)
    : reader(CurrentPlanningReader()), source(g_Scene.GetArea(armyArea)), future(futureTurn), sourceId(armyArea) {
    if(reader) {
        reader->WatchRules();
        if(future)reader->WatchArmyMovement(armyArea,armyIndex);
        else if(armyArea>=0)reader->Watch(armyArea*3);
    }
    if(!source||!source->country||!source->info.enable||armyIndex<0||armyIndex>=source->armyCount)return;
    army=source->GetArmy(armyIndex);
    if(!army||!army->basicAbilities)return;
    attacker=army->country?army->country:source->country;
    navy=army->IsNavy();sailor=army->basicAbilities->CanSailWithoutTransport();
    aiTransport=(source->country->ai||attacker->ai)&&army->IsTransport();
    diplomacy=IsDiplomacyEnabled();aiControlled=IsDiplomacyAiControlled(attacker);
    budget=future?army->basicAbilities->movement:army->movement;
    ready=true;
}

bool AIStrategy::PlanningMoveContext::CanMoveTo(int from,int target) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,GetArmyTransitionMovementCost(army,from,target));
}

bool AIStrategy::PlanningMoveContext::CanMoveToAdjacent(int from,int target,int entryCost) {
    if(!ready||!g_Scene.CheckAdjacent(from,target))return false;
    return CanEnterAdjacent(from,target,entryCost);
}

bool AIStrategy::PlanningMoveContext::CanEnterAdjacent(int from,int target,int entryCost) {
    if(reader)reader->WatchTransit(target,source->country);
    CArea *targetArea=g_Scene.GetArea(target);
    if(!targetArea||!targetArea->info.enable)return false;
    if(reader) {
        reader->WatchTransit(from,attacker);
        if(attacker!=source->country)reader->WatchTransit(target,attacker);
    }
    CCountry *targetOccupant=ResolveDiplomaticAreaTarget(targetArea);
    if (targetArea->armyCount > 0 && targetOccupant != attacker) {
        return false;
    }
    if (diplomacy) {
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled)) {
            return false;
        }
    } else if (source->country->ai && CActionAssist::Instance()->getAlliance(sourceId,target,ALLY) &&
               !CActionAssist::Instance()->getAlliance(sourceId,target,SELF) && !targetArea->info.sea) {
        return false;
    }
    int available=budget;
    CArea *pathArea=g_Scene.GetArea(from);
    if(future&&pathArea&&pathArea->info.sea&&!navy&&!sailor) {
        if(!seaBudgetReady) {
            ArmyDef *transport=CObjectDef::Instance()->GetArmyDef(CARRIER_ARMY,attacker->name);
            seaBudget=transport?transport->movement:1;seaBudgetReady=true;
        }
        available=seaBudget;
    }
    if(available<entryCost)return false;
    if(aiTransport&&!targetArea->info.sea&&targetArea->country!=attacker)return false;
    return future?PlanningCanContainArmy(targetArea,army):targetArea->CanContainArmy(army);
}

static bool CanMoveToArea(int StartAreaID, int TargetAreaID, int ArmyIndex, int ArmyAreaID, bool futureTurn) {
    AIStrategy::PlanningMoveContext context(ArmyAreaID,ArmyIndex,futureTurn);
    return context.CanMoveTo(StartAreaID,TargetAreaID);
}

bool CActionAssist::aiCheckMoveable(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    // Runtime path searches share the same predicate through one movement context.
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, false);
}

bool AIStrategy::CanPlanMoveTo(int fromAreaId, int targetAreaId, int armyIndex, int armyAreaId) {
    return CanMoveToArea(fromAreaId, targetAreaId, armyIndex, armyAreaId, true);
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp", before: &[r############"void CArea::MoveArmyTo(CArea *targetArea) {
    if (targetArea == nullptr || this->country == nullptr ||
        !this->info.enable || !targetArea->info.enable) {
        return;
    }
    bool willOccupy = false;
    bool willComplain = false;
    const char *commander = nullptr;
    if (this->armyCount <= 0 || this->army[0] == nullptr) return;
    CArmy *pArmy = this->army[0];
    if (IsConquestScenarioArmyMovementBlocked(pArmy, this->id)) {
        EnforceConquestScenarioArmyMovementLock(pArmy, this->id);
        return;
    }
    CCountry *movingCountry = pArmy->country != nullptr ? pArmy->country : this->country;
    std::vector<int> movePath = g_Scene.GetMovePathAreaIds(this->id, targetArea->id, 0);
    if (movePath.size() < 2 || movePath.front() != this->id ||
        movePath.back() != targetArea->id) {
        WriteNativeLog("Movement", "movement rejected without valid path start=%d target=%d",
                       this->id, targetArea->id);
        return;
    }
    if (targetArea->country != nullptr) {
        commander = targetArea->country->GetCommanderName();
    }
    int moveCost = GetAreaPathMovementCost(movePath, pArmy);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
        std::vector<CArea *> pathCaptureAreas;
        if (movingCountry != nullptr && movePath.size() > 2) {
            for (int i = 1; i < (int)movePath.size() - 1; i++) {
                CArea *pathArea = g_Scene.GetArea(movePath[i]);
                if (pathArea == nullptr || !pathArea->info.enable || pathArea->armyCount > 0 || !pathArea->CanContainArmy(pArmy))
                    continue;
                if (pathArea->country == movingCountry)
                    continue;
                pathCaptureAreas.push_back(pathArea);
            }
        }

        if (IsDiplomacyEnabled()) {
            std::vector<CCountry *> owners;
            for (CArea *pathArea: pathCaptureAreas) {
                if (pathArea->country != nullptr &&
                    std::find(owners.begin(), owners.end(), pathArea->country) == owners.end()) {
                    owners.push_back(pathArea->country);
                }
            }
            if (targetArea->country != nullptr && targetArea->country != movingCountry &&
                std::find(owners.begin(), owners.end(), targetArea->country) == owners.end()) {
                owners.push_back(targetArea->country);
            }
            bool aiControlled = IsDiplomacyAiControlled(movingCountry);
            for (CCountry *owner: owners) {
                if (!CanCountryOccupyTerritory(movingCountry, owner, aiControlled)) {
                    WriteNativeLog("Diplomacy", "movement occupation rejected start=%d target=%d",
                                   this->id, targetArea->id);
                    return;
                }
            }
            for (CCountry *owner: owners) {
                if (!RegisterDiplomaticOccupation(movingCountry, owner, "territory movement")) {
                    WriteNativeLog("Diplomacy", "movement hostility rejected start=%d target=%d",
                                   this->id, targetArea->id);
                    return;
                }
            }
        }

        for (CArea *pathArea: pathCaptureAreas) {
            CCountry *oldCountry = pathArea->country;
            if (oldCountry != nullptr)
                oldCountry->RemoveArea(pathArea->id);
            movingCountry->AddArea(pathArea->id);
            g_Scene.SetAreaCountry(pathArea->id, movingCountry);
            if (oldCountry != nullptr && oldCountry->IsConquested())
                oldCountry->BeConquestedBy(movingCountry);
        }

        if (movingCountry == targetArea->country) {

            willComplain = false;
        } else {
            willOccupy = true;

            CCountry *targetCountry = targetArea->country;
            if (targetCountry != nullptr) {

                if (targetCountry->ai && movingCountry->ai) {
                    willComplain = false;
                } else{

                    if (movingCountry->alliance == targetCountry->alliance) {

                        willComplain = GetRand() % 2;
                    }
                }

                targetCountry->RemoveArea(targetArea->id);
            } else {
                willComplain = false;
            }

            movingCountry->AddArea(targetArea->id);

            g_Scene.SetAreaCountry(targetArea->id, movingCountry);

            if (targetCountry != nullptr && targetCountry->IsConquested() ) {
                targetCountry->BeConquestedBy(movingCountry);
            }
        }

        this->RemoveArmy(pArmy);
        targetArea->SetMoveInArmy(this, pArmy, willOccupy, willComplain, commander);

        if (targetArea->info.sea && !this->info.sea && !pArmy->IsNavy() &&
            !pArmy->basicAbilities->CanSailWithoutTransport()) {
            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, pArmy->country != nullptr ? pArmy->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
            pArmy->movement = std::min(pArmy->movement, transportMovement);
        }
        pArmy->movement = std::max(0, pArmy->movement - moveCost);
        EnforceConquestScenarioArmyMovementLock(pArmy, targetArea->id);

        if (this->armyCount == 0) {

            g_Scene.AdjacentAreasEncirclement(this->id);
        }

    }
}
"############], after: r############"void CArea::MoveArmyTo(CArea *targetArea) {
    if (targetArea == nullptr || this->country == nullptr ||
        !this->info.enable || !targetArea->info.enable) {
        return;
    }
    bool willOccupy = false;
    bool willComplain = false;
    const char *commander = nullptr;
    if (this->armyCount <= 0 || this->army[0] == nullptr) return;
    CArmy *pArmy = this->army[0];
    if (IsConquestScenarioArmyMovementBlocked(pArmy, this->id)) {
        EnforceConquestScenarioArmyMovementLock(pArmy, this->id);
        return;
    }
    CCountry *movingCountry = pArmy->country != nullptr ? pArmy->country : this->country;
    std::vector<int> movePath = g_Scene.GetMovePathAreaIds(this->id, targetArea->id, 0);
    if (movePath.size() < 2 || movePath.front() != this->id ||
        movePath.back() != targetArea->id) {
        WriteNativeLog("Movement", "movement rejected without valid path start=%d target=%d",
                       this->id, targetArea->id);
        return;
    }
    if (targetArea->country != nullptr) {
        commander = targetArea->country->GetCommanderName();
    }
    int moveCost = GetAreaPathMovementCost(movePath, pArmy);
    if (moveCost <= 0 || moveCost > pArmy->movement) return;

    if (pArmy->movement > 0 && targetArea->CanContainArmy(pArmy)) {
        std::vector<CArea *> pathCaptureAreas;
        if (movingCountry != nullptr && movePath.size() > 2) {
            for (int i = 1; i < (int)movePath.size() - 1; i++) {
                CArea *pathArea = g_Scene.GetArea(movePath[i]);
                if (pathArea == nullptr || !pathArea->info.enable || pathArea->armyCount > 0 || !pathArea->CanContainArmy(pArmy))
                    continue;
                if (pathArea->country == movingCountry)
                    continue;
                pathCaptureAreas.push_back(pathArea);
            }
        }

        if (IsDiplomacyEnabled()) {
            std::vector<CCountry *> owners;
            for (CArea *pathArea: pathCaptureAreas) {
                if (!pathArea->info.sea && pathArea->country != nullptr &&
                    std::find(owners.begin(), owners.end(), pathArea->country) == owners.end()) {
                    owners.push_back(pathArea->country);
                }
            }
            if (!targetArea->info.sea && targetArea->country != nullptr && targetArea->country != movingCountry &&
                std::find(owners.begin(), owners.end(), targetArea->country) == owners.end()) {
                owners.push_back(targetArea->country);
            }
            bool aiControlled = IsDiplomacyAiControlled(movingCountry);
            for (CCountry *owner: owners) {
                if (!CanCountryOccupyTerritory(movingCountry, owner, aiControlled)) {
                    WriteNativeLog("Diplomacy", "movement occupation rejected start=%d target=%d",
                                   this->id, targetArea->id);
                    return;
                }
            }
            for (CCountry *owner: owners) {
                if (!RegisterDiplomaticOccupation(movingCountry, owner, "territory movement")) {
                    WriteNativeLog("Diplomacy", "movement hostility rejected start=%d target=%d",
                                   this->id, targetArea->id);
                    return;
                }
            }
        }

        for (CArea *pathArea: pathCaptureAreas) {
            CCountry *oldCountry = pathArea->country;
            if (oldCountry != nullptr)
                oldCountry->RemoveArea(pathArea->id);
            movingCountry->AddArea(pathArea->id);
            g_Scene.SetAreaCountry(pathArea->id, movingCountry);
            if (!pathArea->info.sea && oldCountry != nullptr && oldCountry->IsConquested())
                oldCountry->BeConquestedBy(movingCountry);
        }

        if (movingCountry == targetArea->country) {

            willComplain = false;
        } else {
            willOccupy = true;

            CCountry *targetCountry = targetArea->country;
            if (targetCountry != nullptr) {

                if (targetCountry->ai && movingCountry->ai) {
                    willComplain = false;
                } else{

                    if (!targetArea->info.sea && movingCountry->alliance == targetCountry->alliance) {

                        willComplain = GetRand() % 2;
                    }
                }

                targetCountry->RemoveArea(targetArea->id);
            } else {
                willComplain = false;
            }

            movingCountry->AddArea(targetArea->id);

            g_Scene.SetAreaCountry(targetArea->id, movingCountry);

            if (!targetArea->info.sea && targetCountry != nullptr && targetCountry->IsConquested() ) {
                targetCountry->BeConquestedBy(movingCountry);
            }
        }

        this->RemoveArmy(pArmy);
        targetArea->SetMoveInArmy(this, pArmy, willOccupy, willComplain, commander);

        if (targetArea->info.sea && !this->info.sea && !pArmy->IsNavy() &&
            !pArmy->basicAbilities->CanSailWithoutTransport()) {
            ArmyDef *transport = CObjectDef::Instance()->GetArmyDef(
                    CARRIER_ARMY, pArmy->country != nullptr ? pArmy->country->name : "others");
            const int transportMovement = transport != nullptr ? transport->movement : 1;
            pArmy->movement = std::min(pArmy->movement, transportMovement);
        }
        pArmy->movement = std::max(0, pArmy->movement - moveCost);
        EnforceConquestScenarioArmyMovementLock(pArmy, targetArea->id);

        if (this->armyCount == 0) {

            g_Scene.AdjacentAreasEncirclement(this->id);
        }

    }
}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp", before: &[r############"void CArea::OccupyArea(CArea *targetArea) {
    if (targetArea == nullptr || this->country == nullptr || this->armyCount <= 0 ||
        !this->info.enable || !targetArea->info.enable) {
        return;
    }

    CArmy *theArmy = this->army[0];
    if (theArmy == nullptr || !targetArea->CanContainArmy(theArmy)) {
        return;
    }
    CCountry *attacker = theArmy->country != nullptr ? theArmy->country : this->country;
    CCountry *targetCountry = targetArea->country;
    if (targetCountry != nullptr && targetCountry != attacker) {
        const bool aiControlled = IsDiplomacyAiControlled(attacker);
        if (!CanCountryOccupyTerritory(attacker, targetCountry, aiControlled) ||
            !RegisterDiplomaticOccupation(attacker, targetCountry, "territory occupation")) {
            WriteNativeLog("Diplomacy", "occupation rejected start=%d target=%d",
                           this->id, targetArea->id);
            return;
        }
    }

    if (this->armyCount > 0) {
        bool isOccupying = false;
        if (attacker != targetCountry) {
            if (targetCountry != nullptr) {
                targetCountry->RemoveArea(targetArea->id);
            }
            attacker->AddArea(targetArea->id);
            g_Scene.SetAreaCountry(targetArea->id, attacker);
            if (targetCountry != nullptr && targetCountry->IsConquested()) {

                targetCountry->BeConquestedBy(attacker);
            }

            isOccupying = true;
        }
        this->RemoveArmy(theArmy);

        targetArea->SetMoveInArmy(this, theArmy, isOccupying, false, nullptr);
        if (this->armyCount == 0) {

            g_Scene.AdjacentAreasEncirclement(this->id);
        }

    }
}
"############], after: r############"void CArea::OccupyArea(CArea *targetArea) {
    if (targetArea == nullptr || this->country == nullptr || this->armyCount <= 0 ||
        !this->info.enable || !targetArea->info.enable) {
        return;
    }

    CArmy *theArmy = this->army[0];
    if (theArmy == nullptr || !targetArea->CanContainArmy(theArmy)) {
        return;
    }
    CCountry *attacker = theArmy->country != nullptr ? theArmy->country : this->country;
    CCountry *targetCountry = targetArea->country;
    if (targetCountry != nullptr && targetCountry != attacker) {
        const bool aiControlled = IsDiplomacyAiControlled(attacker);
        if (!CanCountryOccupyArea(attacker, targetArea, aiControlled) ||
            !RegisterDiplomaticAreaOccupation(attacker, targetArea, "territory occupation")) {
            WriteNativeLog("Diplomacy", "occupation rejected start=%d target=%d",
                           this->id, targetArea->id);
            return;
        }
    }

    if (this->armyCount > 0) {
        bool isOccupying = false;
        if (attacker != targetCountry) {
            if (targetCountry != nullptr) {
                targetCountry->RemoveArea(targetArea->id);
            }
            attacker->AddArea(targetArea->id);
            g_Scene.SetAreaCountry(targetArea->id, attacker);
            if (targetCountry != nullptr && targetCountry->IsConquested()) {

                targetCountry->BeConquestedBy(attacker);
            }

            isOccupying = true;
        }
        this->RemoveArmy(theArmy);

        targetArea->SetMoveInArmy(this, theArmy, isOccupying, false, nullptr);
        if (this->armyCount == 0) {

            g_Scene.AdjacentAreasEncirclement(this->id);
        }

    }
}
"############ },
];
