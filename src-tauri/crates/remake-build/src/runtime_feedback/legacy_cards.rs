use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CardDefs.cpp",
        before: &[r#####"#include "../CardAvailability.h""#####],
        after: r#####"#include "../CardAvailability.h"
#include "../NativeLog.h""#####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CardDefs.cpp",
        before: &[r#####"void CObjectDef::LoadCardDef() {

    TiXmlDocument* Xml = new TiXmlDocument(GetPath("carddef.xml", nullptr));
    CObjectDef::NewCardDefMap().clear();
    ClearCardArtworkCompositions();
    ClearRuntimeCardAvailability();
    if (Xml->LoadFile(TIXML_ENCODING_UNKNOWN)) {
        TiXmlElement *XmlElement = static_cast<TiXmlElement *>(Xml->FirstChild("cards"));
        if (XmlElement != nullptr) {
            for (TiXmlElement *ListElement = XmlElement->FirstChildElement();
                 ListElement != nullptr; ListElement = ListElement->NextSiblingElement()) {

                const char *CountryName = ListElement->Attribute("call");
                if (CountryName != nullptr) {
                    CObjectDef::Instance()->InitCountryCardDefMap(CountryName);
                    for (TiXmlElement *CardListElement = ListElement->FirstChildElement();
                         CardListElement != nullptr;
                         CardListElement = CardListElement->NextSiblingElement()) {
                        const char *CardName = CardListElement->Attribute("name");
                        if (CardName != nullptr) {
                            int Id;
                            if (CardListElement->QueryIntAttribute("id", &Id) != TIXML_SUCCESS ||
                                Id < 0 || Id >= kMaxCardRuntimeCount) {
                                continue;
                            }
                            CardDef *tmp_card_def = new CardDef();
                            ReadRuntimeCardAvailability(Id, CardListElement);
                            const char *CardTitle = CardListElement->Attribute("title");
                            tmp_card_def->name = CardTitle != nullptr && CardTitle[0] != '\0'
                                                 ? CardTitle
                                                 : CardName;
                            tmp_card_def->id = (CARD_ID) Id;
                            const char *ArmyType = CardListElement->Attribute("type");
                            if (ArmyType != nullptr) {
                                if (!strcmp(ArmyType, "navy")) {
                                    tmp_card_def->type = NAVY_TYPE_CARD;
                                } else if (!strcmp(ArmyType, "airforce")) {
                                    tmp_card_def->type = AIR_FORCE_TYPE_CARD;
                                } else if (!strcmp(ArmyType, "development")) {
                                    tmp_card_def->type = DEVELOPMENT_TYPE_CARD;
                                } else if (!strcmp(ArmyType, "strategy")) {
                                    tmp_card_def->type = STRATEGY_TYPE_CARD;
                                } else {
                                    tmp_card_def->type = ARMY_TYPE_CARD;
                                }
                            } else {
                                tmp_card_def->type = ARMY_TYPE_CARD;
                            }
                            int Price, Industry, Round, Tech;
                            int RelatedArmyId, MaxTimes;
                            if (CardListElement->QueryIntAttribute("price", &Price) !=
                                TIXML_SUCCESS)
                                Price = 0;
                            if (CardListElement->QueryIntAttribute("industry", &Industry) !=
                                TIXML_SUCCESS)
                                Industry = 0;
                            if (CardListElement->QueryIntAttribute("round", &Round) !=
                                TIXML_SUCCESS)
                                Round = 0;
                            if (CardListElement->QueryIntAttribute("tech", &Tech) != TIXML_SUCCESS)
                                Tech = 1;

                            if (CardListElement->QueryIntAttribute("relatedArmyId", &RelatedArmyId) != TIXML_SUCCESS)
                                RelatedArmyId = tmp_card_def->id;

                            if (CardListElement->QueryIntAttribute("maxTimes", &MaxTimes) != TIXML_SUCCESS)
                                MaxTimes = 0;
                            tmp_card_def->price = ClampCardDefInt(Price, 0, 999999);
                            tmp_card_def->industry = ClampCardDefInt(Industry, 0, 999999);
                            tmp_card_def->round = ClampCardDefInt(Round, 0, 9999);
                            tmp_card_def->tech = ClampCardDefInt(Tech, 1, 5);
                            tmp_card_def->relatedArmyId = RelatedArmyId;
                            tmp_card_def->maxTimes = ClampCardDefInt(MaxTimes, 0, 9999);
                            const char *Image = CardListElement->Attribute("image");
                            const char *BaseImage = CardListElement->Attribute("baseimage");
                            if (Image != nullptr && Image[0] != '\0') {
                                tmp_card_def->image = Image;
                            } else if (BaseImage != nullptr && BaseImage[0] != '\0') {
                                tmp_card_def->image = BaseImage;
                            } else {
                                tmp_card_def->image = "card_infantry.png";
                            }
                            const char *Intro = CardListElement->Attribute("intro");
                            if (Intro != nullptr) {
                                tmp_card_def->intro = Intro;
                            } else {
                                tmp_card_def->intro = "Infantry Intro";
                            }
                            const char *IntroImage = CardListElement->Attribute("introImage");
                            if (IntroImage != nullptr) {
                                tmp_card_def->introImage = IntroImage;
                            } else {
                                tmp_card_def->introImage = "";
                            }
                            std::string tmp_char(CountryName);

                            CObjectDef::AddNewCardDefToMap(tmp_card_def, tmp_char);
                            ReadCardArtworkComposition(tmp_card_def, CardListElement);
                        }
                    }
                }
            }
        }
    }
    delete Xml;
    RegisterGameplayBuildingCards();

}
"#####],
        after: r#####"void CObjectDef::LoadCardDef() {
    TiXmlDocument xml(GetPath("carddef.xml", nullptr));
    CObjectDef::NewCardDefMap().clear();
    ClearCardArtworkCompositions();
    ClearRuntimeCardAvailability();
    if (!xml.LoadFile(TIXML_ENCODING_UNKNOWN)) {
        WriteNativeLog("card-definitions", "Cannot load or parse carddef.xml");
        return;
    }
    TiXmlElement *root = xml.FirstChildElement("cards");
    if (root == nullptr) {
        WriteNativeLog("card-definitions", "carddef.xml has no cards root");
        return;
    }
    auto readCard = [this](TiXmlElement *CardListElement, const char *CountryName) {
        const char *CardName = CardListElement->Attribute("name");
        if (CardName == nullptr) return;
        int Id;
        if (CardListElement->QueryIntAttribute("id", &Id) != TIXML_SUCCESS ||
            Id < 0 || Id >= kMaxCardRuntimeCount) {
            return;
        }
        CardDef *tmp_card_def = new CardDef();
        ReadRuntimeCardAvailability(Id, CardListElement);
        const char *CardTitle = CardListElement->Attribute("title");
        tmp_card_def->name = CardTitle != nullptr && CardTitle[0] != '\0'
                             ? CardTitle
                             : CardName;
        tmp_card_def->id = (CARD_ID) Id;
        const char *ArmyType = CardListElement->Attribute("type");
        if (ArmyType != nullptr) {
            if (!strcmp(ArmyType, "navy")) {
                tmp_card_def->type = NAVY_TYPE_CARD;
            } else if (!strcmp(ArmyType, "airforce")) {
                tmp_card_def->type = AIR_FORCE_TYPE_CARD;
            } else if (!strcmp(ArmyType, "development")) {
                tmp_card_def->type = DEVELOPMENT_TYPE_CARD;
            } else if (!strcmp(ArmyType, "strategy")) {
                tmp_card_def->type = STRATEGY_TYPE_CARD;
            } else {
                tmp_card_def->type = ARMY_TYPE_CARD;
            }
        } else {
            tmp_card_def->type = ARMY_TYPE_CARD;
        }
        int Price, Industry, Round, Tech;
        int RelatedArmyId, MaxTimes;
        if (CardListElement->QueryIntAttribute("price", &Price) !=
            TIXML_SUCCESS)
            Price = 0;
        if (CardListElement->QueryIntAttribute("industry", &Industry) !=
            TIXML_SUCCESS)
            Industry = 0;
        if (CardListElement->QueryIntAttribute("round", &Round) !=
            TIXML_SUCCESS)
            Round = 0;
        if (CardListElement->QueryIntAttribute("tech", &Tech) != TIXML_SUCCESS)
            Tech = 1;

        if (CardListElement->QueryIntAttribute("relatedArmyId", &RelatedArmyId) != TIXML_SUCCESS)
            RelatedArmyId = tmp_card_def->id;

        if (CardListElement->QueryIntAttribute("maxTimes", &MaxTimes) != TIXML_SUCCESS)
            MaxTimes = 0;
        tmp_card_def->price = ClampCardDefInt(Price, 0, 999999);
        tmp_card_def->industry = ClampCardDefInt(Industry, 0, 999999);
        tmp_card_def->round = ClampCardDefInt(Round, 0, 9999);
        tmp_card_def->tech = ClampCardDefInt(Tech, 1, 5);
        tmp_card_def->relatedArmyId = RelatedArmyId;
        tmp_card_def->maxTimes = ClampCardDefInt(MaxTimes, 0, 9999);
        const char *Image = CardListElement->Attribute("image");
        const char *BaseImage = CardListElement->Attribute("baseimage");
        if (Image != nullptr && Image[0] != '\0') {
            tmp_card_def->image = Image;
        } else if (BaseImage != nullptr && BaseImage[0] != '\0') {
            tmp_card_def->image = BaseImage;
        } else {
            tmp_card_def->image = "card_infantry.png";
        }
        const char *Intro = CardListElement->Attribute("intro");
        if (Intro != nullptr) {
            tmp_card_def->intro = Intro;
        } else {
            tmp_card_def->intro = "Infantry Intro";
        }
        const char *IntroImage = CardListElement->Attribute("introImage");
        if (IntroImage != nullptr) {
            tmp_card_def->introImage = IntroImage;
        } else {
            tmp_card_def->introImage = "";
        }
        std::string tmp_char(CountryName);

        CObjectDef::AddNewCardDefToMap(tmp_card_def, tmp_char);
        ReadCardArtworkComposition(tmp_card_def, CardListElement);
    };
    CObjectDef::Instance()->InitCountryCardDefMap("others");
    for (TiXmlElement *element = root->FirstChildElement("card"); element != nullptr;
         element = element->NextSiblingElement("card")) {
        readCard(element, "others");
    }
    for (int pass = 0; pass < 2; ++pass) {
        for (TiXmlElement *group = root->FirstChildElement(); group != nullptr;
             group = group->NextSiblingElement()) {
            const char *country = group->Attribute("call");
            if (country == nullptr || (std::strcmp(country, "others") == 0) != (pass == 0)) continue;
            CObjectDef::Instance()->InitCountryCardDefMap(country);
            for (TiXmlElement *card = group->FirstChildElement(); card != nullptr;
                 card = card->NextSiblingElement()) {
                readCard(card, country);
            }
        }
    }
    RegisterGameplayBuildingCards();
    WriteNativeLog("card-definitions", "Loaded %zu default cards in %zu country groups",
                   GetCardIdsForCountry("others").size(), NewCardDefMap().size());
}
"#####,
    },
];
