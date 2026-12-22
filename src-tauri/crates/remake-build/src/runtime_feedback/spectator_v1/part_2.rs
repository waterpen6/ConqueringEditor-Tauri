use super::super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.cpp", before: &[r############"    }
    for(auto e=root->FirstChildElement("scenarios");e;e=e->NextSiblingElement("scenarios")){
        d.fields(e,"|file||mapId||enabledResources||stocks||yields||buildings||victory||greatVictory||llm|","|enabledResources||stocks||yields||buildings|");
        const std::string file=Text(e,"file");Scenario s;s.map=d.number(e,"mapId",0,INT_MAX);
        if(!SafeName(file,128)||file.find_first_of("/\\:")!=std::string::npos||file.size()<4||file.substr(file.size()-4)!=".xml"||s.map<=0)d.ok=false;
        for(auto r=e->FirstChildElement("enabledResources");r;r=r->NextSiblingElement("enabledResources")){std::string id=r->GetText()?r->GetText():"";if(!resourceIds.count(id)||!s.enabled.insert(id).second)d.ok=false;}
"############], after: r############"    }
    for(auto e=root->FirstChildElement("scenarios");e;e=e->NextSiblingElement("scenarios")){
        d.fields(e,"|file||mapId||spectator||enabledResources||stocks||yields||buildings||victory||greatVictory||llm|","|enabledResources||stocks||yields||buildings|");
        const std::string file=Text(e,"file");Scenario s;s.map=d.number(e,"mapId",0,INT_MAX);
        const std::string spectator=Text(e,"spectator","false");
        if(spectator!="true"&&spectator!="false")d.ok=false;
        s.spectator=spectator=="true";
        if(!SafeName(file,128)||file.find_first_of("/\\:")!=std::string::npos||file.size()<4||file.substr(file.size()-4)!=".xml"||s.map<=0)d.ok=false;
        for(auto r=e->FirstChildElement("enabledResources");r;r=r->NextSiblingElement("enabledResources")){std::string id=r->GetText()?r->GetText():"";if(!resourceIds.count(id)||!s.enabled.insert(id).second)d.ok=false;}
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.cpp", before: &[r############"}
CCountry *GameplayObjectivePlayer(CGameManager *manager){
    if(!manager)return nullptr;
    CCountry *player=nullptr;
    if(!Gameplay::runtime.player.empty())for(auto country:manager->allCountry)
"############], after: r############"}
CCountry *GameplayObjectivePlayer(CGameManager *manager){
    if(!manager||IsGameplaySpectator())return nullptr;
    CCountry *player=nullptr;
    if(!Gameplay::runtime.player.empty())for(auto country:manager->allCountry)
"############ },
    SourcePatch { path: "app/src/main/cpp/code/GameplayRules.cpp", before: &[r############"    runtime.completedRounds=loaded?manager->currentTurnNumMinusOne:0;
    if(loaded&&s){
        auto &legacy=config.scenarios[runtime.file];legacy.victory=Group{};legacy.great=Group{};
        TiXmlDocument xml;xml.Parse(config.xml.c_str(),nullptr,TIXML_ENCODING_UTF8);
        auto root=xml.FirstChildElement("gameplayRules");if(!root)return Fail("legacy rules snapshot");
        for(auto e=root->FirstChildElement("scenarios");e;e=e->NextSiblingElement("scenarios"))if(Text(e,"file")==runtime.file){
            for(const char *key:{"victory","greatVictory"})while(auto node=e->FirstChildElement(key))e->RemoveChild(node);
        }
        config.xml=XmlString(root);
    }
    for(const auto &area:runtime.buildings){CArea *a=g_Scene.GetArea(area.first);if(!a||!a->info.enable)return Fail("initial building area unavailable");}
    if(!ValidateRuntime(manager))return false;
    NormalizeBuildingOccupancy();
"############], after: r############"    runtime.completedRounds=loaded?manager->currentTurnNumMinusOne:0;
    if(loaded&&s){
        auto &legacy=config.scenarios[runtime.file];legacy.victory=Group{};legacy.great=Group{};legacy.spectator=false;
        TiXmlDocument xml;xml.Parse(config.xml.c_str(),nullptr,TIXML_ENCODING_UTF8);
        auto root=xml.FirstChildElement("gameplayRules");if(!root)return Fail("legacy rules snapshot");
        for(auto e=root->FirstChildElement("scenarios");e;e=e->NextSiblingElement("scenarios"))if(Text(e,"file")==runtime.file){
            for(const char *key:{"victory","greatVictory","spectator"})while(auto node=e->FirstChildElement(key))e->RemoveChild(node);
        }
        config.xml=XmlString(root);
    }
    for(const auto &area:runtime.buildings){CArea *a=g_Scene.GetArea(area.first);if(!a||!a->info.enable)return Fail("initial building area unavailable");}
    if(IsGameplaySpectator())runtime.player.clear();
    if(!ValidateRuntime(manager))return false;
    NormalizeBuildingOccupancy();
"############ },
];
