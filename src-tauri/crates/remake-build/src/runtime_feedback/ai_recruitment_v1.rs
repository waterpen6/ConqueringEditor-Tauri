use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"                recovery=std::max(recovery,GetCommanderAbility(victim->country->GetCommanderLevel())->armyAbility.turnRecovery);
            const int damage=static_cast<int>(hit.mean-(immediateAssault?0:std::max(0,recovery)*(1-hit.lethalLower)));
            value += DamageWorth(victim,std::max(0,damage));
            value += static_cast<int>((UnitStrategicValue(victim)/3+VictoryAttackValue(victim))*hit.lethalLower);
        }
    }
    // A card is spent once; troops and infrastructure keep contributing next turn.
    return value - Cost(country, card, target->id) * 2;
}

int RecruitmentValue(CCountry *country, CArea *area, CardDef *card) {
    ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId, country->name);
    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = std::max(OffensiveRecruitmentNeed(country, area->id), CampaignRecruitmentNeed(country, area->id));
    const bool protection = HasThreatenedRemote(country, area);
    const int need = defense + offense + (protection ? 120 : 0);
    if (need <= 0) return 0;
    const bool support = ability->attackClass == ARMY_ATTACK_ARTILLERY || ability->attackClass == ARMY_ATTACK_ROCKET ||
        ability->targetingMode == ARMY_TARGET_RANGE || ability->UsesCombatRadius();
    double matchup = 1.0; int enemies = 0;
    for (const auto &contact : EnemyContactView(area->id,1)) {
            CArmy *opponent = contact.army;
            if (!opponent || !opponent->basicAbilities) continue;
            matchup += GetArmyMatchupDamageMultiplier(ability, opponent->basicAbilities) /
                std::max(0.1f, GetArmyMatchupDamageMultiplier(opponent->basicAbilities, ability));
            if (!opponent->basicAbilities->CanCounter(ability->attackClass)) matchup += 0.3;
            ++enemies;
    }
    matchup = std::max(0.25, std::min(3.0, matchup / (enemies + 1)));
    const double fire = (ability->minAttack + ability->maxAttack) * 2.5 * ability->attackMultiplier;
    const double power = ability->hp / std::max(0.1f, ability->receivedDamageMultiplier) + fire * 4 * matchup;
    int capturers = 0, screens = 0, guns = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *unit = area->GetArmy(i);
        if (unit->basicAbilities->canOccupy) ++capturers;
        if (IsRemote(unit)) ++guns; else if (!unit->IsTransport()) ++screens;
    }
    int value = static_cast<int>(std::min<double>(need, power) * 900 / (80 + Cost(country, card, area->id)));
    value += DefensePriority(country, area->id) * static_cast<int>(std::min<double>(need, power)) / std::max(1, need);
    if (offense > 0 && capturers == 0) value += ability->canOccupy ? 180 : -180;
    if (protection && screens == 0) value += support || !ability->canOccupy ? -600 : 350;
    if (support && guns >= screens + 1) value -= 250;
    if(defense>0&&DefenseDeadline(country,area->id)==1&&screens==0) {
        if(ability->counterMask==0)value-=600;
        else value+=300+static_cast<int>(std::min<double>(300,power));
    }
    if (offense > defense) value += std::min(120, ability->movement * 30);
    return value;
"######],
        after: r######"                recovery=std::max(recovery,GetCommanderAbility(victim->country->GetCommanderLevel())->armyAbility.turnRecovery);
            const int damage=static_cast<int>(hit.mean-(immediateAssault?0:std::max(0,recovery)*(1-hit.lethalLower)));
            value += DamageWorth(victim,std::max(0,damage));
            value += static_cast<int>((UnitStrategicValue(victim)/3+VictoryAttackValue(victim))*hit.lethalLower);
        }
    }
    // A card is spent once; troops and infrastructure keep contributing next turn.
    return value - Cost(country, card, target->id) * 2;
}

int RecruitmentValue(CCountry *country, CArea *area, CardDef *card, bool groundInvestment = false) {
    ArmyDef *ability = CObjectDef::Instance()->GetArmyDef(card->relatedArmyId, country->name);
    if (!ability) return 0;
    const int defense = DefenseNeed(country, area->id), offense = std::max(OffensiveRecruitmentNeed(country, area->id), CampaignRecruitmentNeed(country, area->id));
    const bool protection = HasThreatenedRemote(country, area);
    const int need = defense + offense + (protection ? 120 : 0);
    if (need <= 0 && !groundInvestment) return 0;
    const bool support = ability->attackClass == ARMY_ATTACK_ARTILLERY || ability->attackClass == ARMY_ATTACK_ROCKET ||
        ability->targetingMode == ARMY_TARGET_RANGE || ability->UsesCombatRadius();
    double matchup = 1.0; int enemies = 0;
    for (const auto &contact : EnemyContactView(area->id,1)) {
            CArmy *opponent = contact.army;
            if (!opponent || !opponent->basicAbilities) continue;
            matchup += GetArmyMatchupDamageMultiplier(ability, opponent->basicAbilities) /
                std::max(0.1f, GetArmyMatchupDamageMultiplier(opponent->basicAbilities, ability));
            if (!opponent->basicAbilities->CanCounter(ability->attackClass)) matchup += 0.3;
            ++enemies;
    }
    matchup = std::max(0.25, std::min(3.0, matchup / (enemies + 1)));
    const double fire = (ability->minAttack + ability->maxAttack) * 2.5 * ability->attackMultiplier;
    const double power = ability->hp / std::max(0.1f, ability->receivedDamageMultiplier) + fire * 4 * matchup;
    int capturers = 0, screens = 0, guns = 0;
    for (int i = 0; i < area->armyCount; ++i) {
        CArmy *unit = area->GetArmy(i);
        if (unit->basicAbilities->canOccupy) ++capturers;
        if (IsRemote(unit)) ++guns; else if (!unit->IsTransport()) ++screens;
    }
    double pressure = std::max(
        std::max(0, country->GetCardPrice(card)) / static_cast<double>(std::max(1, country->money)),
        std::max(0, country->GetCardIndustry(card)) / static_cast<double>(std::max(1, country->industry)));
    for (const auto &cost : GameplayCardResourceCosts(country, card, area->id))
        if (cost.amount > 0) pressure = std::max(pressure, cost.amount / static_cast<double>(std::max(1, cost.stock)));
    pressure = std::min(1.0, pressure);
    const double lastingPower = power * (1.6 - pressure * 0.8);
    const double efficiency = std::min(300.0, power * 120 / (80 + Cost(country, card, area->id)));
    int value = static_cast<int>(std::min(1000000.0, lastingPower + std::min<double>(need, power) * 0.5 + efficiency));
    value += DefensePriority(country, area->id) * static_cast<int>(std::min<double>(need, power)) / std::max(1, need);
    if (offense > 0 && capturers == 0) value += ability->canOccupy ? 180 : -180;
    if (protection && screens == 0) value += support || !ability->canOccupy ? -600 : 350;
    if (support && guns >= screens + 1) value -= 250;
    if(defense>0&&DefenseDeadline(country,area->id)==1&&screens==0) {
        if(ability->counterMask==0)value-=600;
        else value+=300+static_cast<int>(std::min<double>(300,power));
    }
    if (offense > defense) value += std::min(120, ability->movement * 30);
    return value;
"######,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/ai/AICardPlanning.cpp",
        before: &[r######"            if(cost>=distance[next])continue;
            distance[next]=static_cast<int>(cost);queue.emplace(distance[next],next);
        }
    }
    return distance;
}

bool ChooseGroundProduction(CCountry *country,ActionNode &action,bool &saving) {
    const auto &distance=GroundFrontDistances(country);
    CardDef *best=nullptr;int bestArea=-1,bestPriority=-1,bestDistance=INT_MAX,bestValue=INT_MIN;
    struct Purchase { CardDef *card;ArmyDef *ability;int area,role,need;bool emergency,ready; };
    std::vector<Purchase> candidates;
    bool canSave=false;int cheapestHeavyIndustry=INT_MAX;
    const bool defenseEmergency=HasDefenseEmergency(country);
    const long long nextMoney=country->money+std::max(0,country->GetTaxes()-GetCountryUnitMaintenanceCost(country,false));
    const long long nextIndustry=country->industry+std::max(0,country->GetIndustrys()-GetCountryUnitMaintenanceCost(country,true));
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||card->type!=ARMY_TYPE_CARD||!country->IsCardUnlock(card)||country->GetCardRounds(id)>0||
           IsConquestScenarioCardUseRestricted(country,card))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(!ability||ability->IsNavy()||ability->IsAirForce()||ability->IsTransport()||ability->movement<=0)continue;
        const int role=GroundUnitRole(ability,country);const bool heavy=role>=2;
        const bool affordable=country->CanBuyCard(card);
        for(int areaId:country->areaIdList) {
            CArea *area=g_Scene.GetArea(areaId);
            if(!area||!area->info.enable||area->info.sea||area->country!=country||distance[areaId]==INT_MAX||
               area->armyDrafting||!AreaHasUnitSpace(area)||!country->CountryTroopSummonConditionCheck(card,areaId))continue;
            const int need=std::max(DefenseNeed(country,areaId),std::max(OffensiveRecruitmentNeed(country,areaId),CampaignRecruitmentNeed(country,areaId)));
            const bool emergency=DefenseNeed(country,areaId)>0&&DefenseDeadline(country,areaId)==1;
            if(need<=0&&distance[areaId]>std::max(1,ability->movement)*2)continue;
            if(heavy)cheapestHeavyIndustry=std::min(cheapestHeavyIndustry,std::max(0,country->GetCardIndustry(card)));
            const bool ready=affordable&&Ready(country,card,areaId,-1,emergency,true);
            if(!ready&&heavy&&!defenseEmergency&&nextMoney>=country->GetCardPrice(card)&&nextIndustry>=country->GetCardIndustry(card)&&
               (country->money<country->GetCardPrice(card)||country->industry<country->GetCardIndustry(card))) {
                bool resources=true;
                for(const auto &cost:GameplayCardResourceCosts(country,card,areaId))
                    if(cost.amount>0&&(!cost.enabled||cost.stock<cost.amount))resources=false;
                canSave|=resources;
            }
            candidates.push_back({card,ability,areaId,role,need,emergency,ready});
        }
    }
    // Compare industry against usable heavy production, not against a light card
    // which has already passed affordability. A MOD without heavies still fills its line.
    const bool lowIndustry=cheapestHeavyIndustry==INT_MAX||country->industry<cheapestHeavyIndustry;
    for(const auto &candidate:candidates) {
        if(!candidate.ready)continue;
        const bool heavy=candidate.role>=2;
        if(!heavy&&!candidate.emergency&&!lowIndustry&&candidate.need<=0)continue;
        const int priority=candidate.emergency?3:heavy?2:1;
        const int value=RecruitmentValue(country,g_Scene.GetArea(candidate.area),candidate.card);
        if(priority>bestPriority||(priority==bestPriority&&(distance[candidate.area]<bestDistance||
           (distance[candidate.area]==bestDistance&&value>bestValue)))) {
            best=candidate.card;bestArea=candidate.area;bestPriority=priority;bestDistance=distance[bestArea];bestValue=value;
        }
    }
    auto &memory=longCampaigns[country->id].ground;const int round=g_GameManager.currentTurnNumMinusOne+1;
    saving=canSave&&bestPriority<2&&!defenseEmergency&&memory.savingRound!=round-1;
    if(saving){memory.savingRound=round;return false;}
    if(!best)return false;
    SetCard(action,best,bestArea);return true;
}

bool GroundInvestmentActive(CCountry *country) {
    const auto &front=GroundFrontDistances(country);
    return std::any_of(front.begin(),front.end(),[](int distance){return distance!=INT_MAX;});
}

"######],
        after: r######"            if(cost>=distance[next])continue;
            distance[next]=static_cast<int>(cost);queue.emplace(distance[next],next);
        }
    }
    return distance;
}

bool ChooseGroundProduction(CCountry *country,ActionNode &action,bool &saving) {
    const auto &distance=GroundFrontDistances(country);
    CardDef *best=nullptr;int bestArea=-1,bestPriority=-1,bestDistance=INT_MAX,bestValue=INT_MIN;
    struct Purchase { CardDef *card;int area,role,value,turns;bool emergency,ready,save; };
    std::vector<Purchase> candidates;
    int counts[4]={},available[4]={};
    for(int areaId:country->areaIdList) {
        CArea *area=g_Scene.GetArea(areaId);
        if(!area||!area->info.enable||area->country!=country||area->info.sea||distance[areaId]==INT_MAX)continue;
        auto count=[&](CArmy *army) {
            if(!army||!army->basicAbilities||army->hp<=0||army->country!=country||army->IsTransport())return;
            const int role=GroundUnitRole(army->basicAbilities,country);
            if(role>0)++counts[role];
        };
        for(int i=0;i<area->armyCount;++i)count(area->GetArmy(i));
        count(area->armyDrafting);
    }
    const bool defenseEmergency=HasDefenseEmergency(country);
    const long long nextMoney=static_cast<long long>(country->money)+country->GetTaxes()-GetCountryUnitMaintenanceCost(country,false);
    const long long nextIndustry=static_cast<long long>(country->industry)+country->GetIndustrys()-GetCountryUnitMaintenanceCost(country,true);
    for(CARD_ID id:CObjectDef::Instance()->GetCardIdsForCountry(country->name)) {
        CardDef *card=CObjectDef::Instance()->GetCardDef(id,country);
        if(!card||card->type!=ARMY_TYPE_CARD||!country->IsCardUnlock(card)||country->GetCardRounds(id)>0||
           IsRuntimeCardDisabled(id,country->name)||IsConquestScenarioCardUseRestricted(country,card))continue;
        ArmyDef *ability=CObjectDef::Instance()->GetArmyDef(card->relatedArmyId,country->name);
        if(!ability||ability->IsNavy()||ability->IsAirForce()||ability->IsTransport()||ability->movement<=0)continue;
        const int role=GroundUnitRole(ability,country);const bool heavy=role>=2;
        const bool affordable=country->CanBuyCard(card);
        for(int areaId:country->areaIdList) {
            CArea *area=g_Scene.GetArea(areaId);
            if(!area||!area->info.enable||area->info.sea||area->country!=country||distance[areaId]==INT_MAX||
               area->armyDrafting||!AreaHasUnitSpace(area)||!country->CountryTroopSummonConditionCheck(card,areaId))continue;
            const int need=std::max(DefenseNeed(country,areaId),std::max(OffensiveRecruitmentNeed(country,areaId),CampaignRecruitmentNeed(country,areaId)));
            const bool emergency=DefenseNeed(country,areaId)>0&&DefenseDeadline(country,areaId)==1;
            if(need<=0&&distance[areaId]>std::max(1,ability->movement)*2)continue;
            const bool ready=affordable&&Ready(country,card,areaId,-1,emergency,true);
            bool save=false;
            if(!ready&&heavy&&!defenseEmergency&&nextMoney>=country->GetCardPrice(card)&&nextIndustry>=country->GetCardIndustry(card)&&
               (country->money<country->GetCardPrice(card)||country->industry<country->GetCardIndustry(card))) {
                bool resources=CanAffordGameplayCard(country,card);
                for(const auto &cost:GameplayCardResourceCosts(country,card,areaId))
                    if(cost.amount>0&&(!cost.enabled||cost.stock<cost.amount))resources=false;
                save=resources;
            }
            if(!ready&&!save)continue;
            const int turns=distance[areaId]/std::max(1,ability->movement);
            int value=RecruitmentValue(country,area,card,true);
            if(!emergency)value=static_cast<int>(value*5LL/(5LL+turns));
            candidates.push_back({card,areaId,role,value,turns,emergency,ready,save});
            if(ready)available[role]=1;
        }
    }
    const int shares[4]={0,1,2,1};
    int preferred=0;
    for(int role:{2,3,1})if(available[role]&&
        (preferred==0||(counts[role]+1LL)*shares[preferred]<(counts[preferred]+1LL)*shares[role]))preferred=role;
    for(const auto &candidate:candidates) {
        if(!candidate.ready)continue;
        CArea *area=g_Scene.GetArea(candidate.area);
        bool needsScreen=candidate.role==3&&HasThreatenedRemote(country,area);
        for(int i=0;needsScreen&&i<area->armyCount;++i) {
            CArmy *army=area->GetArmy(i);
            if(!army->IsTransport()&&!IsRemote(army))needsScreen=false;
        }
        const int priority=candidate.emergency?3:candidate.role==preferred&&!needsScreen?2:1;
        if(priority>bestPriority||(priority==bestPriority&&(candidate.value>bestValue||
           (candidate.value==bestValue&&candidate.turns<bestDistance)))) {
            best=candidate.card;bestArea=candidate.area;bestPriority=priority;bestDistance=candidate.turns;bestValue=candidate.value;
        }
    }
    auto &memory=longCampaigns[country->id].ground;const int round=g_GameManager.currentTurnNumMinusOne+1;
    const bool canSave=std::any_of(candidates.begin(),candidates.end(),[&](const Purchase &candidate) {
        const bool wantsHeavy=preferred!=1||counts[1]*3LL>=counts[2]+counts[3];
        return candidate.save&&(!best||(wantsHeavy&&candidate.value*4LL>bestValue*5LL));
    });
    saving=canSave&&!defenseEmergency&&memory.savingRound!=round-1;
    if(saving){memory.savingRound=round;return false;}
    if(!best)return false;
    SetCard(action,best,bestArea);return true;
}

bool GroundInvestmentActive(CCountry *country) {
    const auto &front=GroundFrontDistances(country);
    return std::any_of(front.begin(),front.end(),[](int distance){return distance!=INT_MAX;});
}

"######,
    },
];
