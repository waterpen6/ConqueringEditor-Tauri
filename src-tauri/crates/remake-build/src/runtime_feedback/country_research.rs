use super::SourcePatch;

pub(super) const CARD_ABI: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/easytech/includes/easytech/CardDef.h",
        before: &[r####"#ifndef EASYMOD_CARDDEF_H
#define EASYMOD_CARDDEF_H

#include "includes/string.h"
#include "CARD_ID.h"
#include <vector>

enum CARD_TYPE{
    ARMY_TYPE_CARD, NAVY_TYPE_CARD, AIR_FORCE_TYPE_CARD, DEVELOPMENT_TYPE_CARD, STRATEGY_TYPE_CARD
};

struct CardDef {
    std_string name;
    std_string image;
    std_string intro;
    std_string introImage;
    enum CARD_ID id;
    CARD_TYPE type;
    int price;
    int industry;
    int round;
    int tech;
    int relatedArmyId;
    int maxTimes;

    int GetCardRound();
    void SetCardRound(struct CCountry* country_in);
    int GetCardMaxTimes();
    bool CheckIfTimesFull(struct CCountry * country_in);
    int GetCardRoundIfTimesFull();
    void DealWithCardRoundAndTimes(struct CCountry* country_in);
    void PlusTimesCount(struct CCountry* country_in);
};

struct ToNewCardDef{
    std::map<int , CardDef*> mapCarddef;
    std::vector<CARD_ID> orderedCardIds;
};

#endif
"####],
        after: r####"#ifndef EASYMOD_CARDDEF_H
#define EASYMOD_CARDDEF_H

#include "includes/string.h"
#include "CARD_ID.h"
#include <vector>
#include <cstddef>

enum CARD_TYPE{
    ARMY_TYPE_CARD, NAVY_TYPE_CARD, AIR_FORCE_TYPE_CARD, DEVELOPMENT_TYPE_CARD, STRATEGY_TYPE_CARD
};

struct CardDef {
    std_string name;
    std_string image;
    std_string intro;
    enum CARD_ID id;
    CARD_TYPE type;
    int price;
    int industry;
    int round;
    int tech;
    int relatedArmyId;
    int maxTimes;
    std_string introImage;

    int GetCardRound();
    void SetCardRound(struct CCountry* country_in);
    int GetCardMaxTimes();
    bool CheckIfTimesFull(struct CCountry * country_in);
    int GetCardRoundIfTimesFull();
    void DealWithCardRoundAndTimes(struct CCountry* country_in);
    void PlusTimesCount(struct CCountry* country_in);
};

static_assert(sizeof(std_string) == sizeof(void*), "CardDef requires the native engine string ABI");
static_assert(offsetof(CardDef, id) == 3 * sizeof(void*), "CardDef id must retain the native engine ABI");
static_assert(offsetof(CardDef, tech) == 3 * sizeof(void*) + 5 * sizeof(int), "CardDef fields must retain the native engine ABI");

struct ToNewCardDef{
    std::map<int , CardDef*> mapCarddef;
    std::vector<CARD_ID> orderedCardIds;
};

#endif
"####,
    },
];

pub(super) const CARD_RULES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp",
        before: &[r####"    if (Card == nullptr) {
        return false;
    }
"####],
        after: r####"    if (Card == nullptr) {
        return false;
    }
    if (IsConquestScenarioCardUseRestricted(this, Card)) return false;
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/GameUseCard.cpp",
        before: &[r####"        if ((this->tech > 4) || (this->techTurn > 0)) {
"####],
        after: r####"        if ((this->tech > 4) || (this->techTurn > 0) || this->GetCardRounds(Card->id) > 0) {
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GUICardRelated.cpp",
        before: &[r####"                    GUI_tmp->coolDown = Country->techTurn;
"####],
        after: r####"                    GUI_tmp->coolDown = std::max(GUI_tmp->coolDown, Country->techTurn);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GUICardRelated.cpp",
        before: &[r####"                if(!CanAffordGameplayCard(Country,card_tmp) ||
                    (IsGameplayBuildingCard(card_tmp)&&!Country->CanBuyCard(card_tmp)))GUI_tmp->notGrey=false;
"####],
        after: r####"                if (!Country->CanBuyCard(card_tmp)) GUI_tmp->notGrey = false;
"####,
    },
];

pub(super) const COUNTRY_NAMES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/CountryDisplayName.h",
        before: &[r####"#ifndef REMAKE_COUNTRY_DISPLAY_NAME_H
#define REMAKE_COUNTRY_DISPLAY_NAME_H

const char *LookupCountryDisplayName(const char *code);

#endif
"####, r####"#ifndef REMAKE_COUNTRY_DISPLAY_NAME_H
#define REMAKE_COUNTRY_DISPLAY_NAME_H

const char *LookupCountryDisplayName(const char *code);
struct CCountry;
const char *ScenarioCountryDisplayName(CCountry *country);

#endif
"####],
        after: r####"#ifndef REMAKE_COUNTRY_DISPLAY_NAME_H
#define REMAKE_COUNTRY_DISPLAY_NAME_H

const char *LookupCountryDisplayName(const char *code);
void ResetCountryDisplayNames();
const char *CountryProfileDisplayName(const char *scenario, const char *id);
struct CCountry;
const char *ScenarioCountryDisplayName(CCountry *country);

#endif
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp",
        before: &[r####"static const char *GetCountryDisplayName(CCountry *country) {
    if (country == nullptr) {
        return "未知国家";
    }
    const char *display = LookupCountryDisplayName(country->name);
    if (display != nullptr) {
        return display;
    }
    display = LookupCountryDisplayName(country->id);
    if (display != nullptr) {
        return display;
    }
    if (country->name[0] != '\0') {
        return country->name;
    }
    if (country->id[0] != '\0') {
        return country->id;
    }
    return "未知国家";
}

"####, r####"const char *ScenarioCountryDisplayName(CCountry *country) {
    struct Label { std::string name, alliance, camp; };
    static std::string loadedScenario;
    static std::map<std::string, std::string> labels;
    const std::string scenario = g_GameManager.battleFileName;
    if (loadedScenario != scenario) {
        loadedScenario = scenario;
        labels.clear();
        TiXmlDocument xml(GetPath(scenario.c_str(), nullptr));
        if (!xml.LoadFile(TIXML_ENCODING_UNKNOWN)) {
            WriteNativeLog("CountryLabel", "cannot load scenario labels: %s", scenario.c_str());
            return nullptr;
        }
        TiXmlElement *battle = xml.FirstChildElement("battle");
        std::map<std::string, Label> entries;
        if (battle != nullptr) for (auto *list = battle->FirstChildElement(); list; list = list->NextSiblingElement()) {
            const char *name = list->Attribute("name");
            if (name == nullptr || std::strcmp(name, "country") != 0) continue;
            for (auto *entry = list->FirstChildElement(); entry; entry = entry->NextSiblingElement()) {
                const char *id = entry->Attribute("id");
                const char *label = entry->Attribute("label");
                if (id == nullptr || label == nullptr || label[0] == '\0') continue;
                const char *alliance = entry->Attribute("alliance");
                const char *camp = entry->Attribute("campLabel");
                entries[id] = {label, alliance ? alliance : "", camp ? camp : ""};
            }
        }
        for (const auto &entry : entries) {
            const Label &label = entry.second;
            bool ambiguous = false;
            for (const auto &other : entries)
                if (label.name == other.second.name && label.alliance != other.second.alliance) {
                    ambiguous = true;
                    break;
                }
            labels[entry.first] = label.name;
            if (ambiguous) labels[entry.first] += "（" + (label.camp.empty()
                    ? "阵营 " + label.alliance : label.camp) + "）";
        }
    }
    auto found = labels.find(country->id);
    if (found == labels.end()) found = labels.find(country->name);
    return found == labels.end() ? nullptr : found->second.c_str();
}

static const char *GetLegacyCountryDisplayName(CCountry *country) {
    if (country == nullptr) {
        return "未知国家";
    }
    const char *display = LookupCountryDisplayName(country->name);
    if (display != nullptr) {
        return display;
    }
    display = LookupCountryDisplayName(country->id);
    if (display != nullptr) {
        return display;
    }
    if (country->name[0] != '\0') {
        return country->name;
    }
    if (country->id[0] != '\0') {
        return country->id;
    }
    return "未知国家";
}

static const char *GetCountryDisplayName(CCountry *country) {
    const char *label = country != nullptr ? ScenarioCountryDisplayName(country) : nullptr;
    return label != nullptr ? label : GetLegacyCountryDisplayName(country);
}

"####],
        after: r####"namespace {
bool countryNamesLoaded = false;
std::map<std::string, std::string> profileCountryNames;
std::set<std::pair<std::string, std::string> > scenarioNameOverrides;
std::string countryNamesScenario;
std::map<std::string, std::string> scenarioCountryNames;

std::string CountryScenarioKey(const char *file) {
    std::string key = file != nullptr ? file : "";
    const size_t slash = key.find_last_of("/\\");
    if (slash != std::string::npos) key.erase(0, slash + 1);
    for (char &c : key) if (c >= 'A' && c <= 'Z') c += 'a' - 'A';
    return key;
}

void LoadProfileCountryNames() {
    if (countryNamesLoaded) return;
    countryNamesLoaded = true;
    const char *path = GetPath("country_display_names.xml", nullptr);
    ecFile file;
    if (path == nullptr || !file.Open(path, "rb")) return;
    const long length = file.GetSize();
    if (length <= 0 || length > 2 * 1024 * 1024) {
        file.Close();
        WriteNativeLog("CountryLabel", "invalid country display names size");
        return;
    }
    std::string bytes(static_cast<size_t>(length), '\0');
    const bool read = file.Read(&bytes[0], length);
    file.Close();
    TiXmlDocument document;
    if (read) document.Parse(bytes.c_str(), nullptr, TIXML_ENCODING_UTF8);
    TiXmlElement *root = document.FirstChildElement("country_display_names");
    int version = 0;
    if (!read || document.error || root == nullptr ||
        root->QueryIntAttribute("version", &version) != TIXML_SUCCESS || version != 1) {
        WriteNativeLog("CountryLabel", "invalid country display names XML");
        return;
    }
    for (auto *entry = root->FirstChildElement("country"); entry; entry = entry->NextSiblingElement("country")) {
        const char *id = entry->Attribute("id");
        if (id == nullptr || id[0] == '\0') continue;
        const char *name = entry->Attribute("name");
        if (name != nullptr && name[0] != '\0') profileCountryNames[id] = name;
    }
    for (auto *entry = root->FirstChildElement("override"); entry; entry = entry->NextSiblingElement("override")) {
        const char *id = entry->Attribute("id");
        const char *scenario = entry->Attribute("scenario");
        if (id != nullptr && scenario != nullptr) scenarioNameOverrides.insert({CountryScenarioKey(scenario), id});
    }
}
}

void ResetCountryDisplayNames() {
    countryNamesLoaded = false;
    profileCountryNames.clear();
    scenarioNameOverrides.clear();
    countryNamesScenario.clear();
    scenarioCountryNames.clear();
}

const char *CountryProfileDisplayName(const char *scenario, const char *id) {
    if (id == nullptr || id[0] == '\0') return nullptr;
    LoadProfileCountryNames();
    if (scenarioNameOverrides.count({CountryScenarioKey(scenario), id})) return nullptr;
    const auto found = profileCountryNames.find(id);
    return found == profileCountryNames.end() ? nullptr : found->second.c_str();
}

const char *ScenarioCountryDisplayName(CCountry *country) {
    if (country == nullptr) return nullptr;
    const std::string scenario = g_GameManager.battleFileName;
    if (countryNamesScenario != scenario) {
        countryNamesScenario = scenario;
        scenarioCountryNames.clear();
        TiXmlDocument document(GetPath(scenario.c_str(), nullptr));
        if (!document.LoadFile(TIXML_ENCODING_UNKNOWN)) {
            WriteNativeLog("CountryLabel", "cannot load scenario labels: %s", scenario.c_str());
            return CountryProfileDisplayName(scenario.c_str(), country->id);
        }
        struct Label { std::string name, alliance, camp; };
        std::map<std::string, Label> entries;
        TiXmlElement *battle = document.FirstChildElement("battle");
        if (battle != nullptr) for (auto *list = battle->FirstChildElement(); list; list = list->NextSiblingElement()) {
            const char *kind = list->Attribute("name");
            if (kind == nullptr || std::strcmp(kind, "country") != 0) continue;
            for (auto *entry = list->FirstChildElement(); entry; entry = entry->NextSiblingElement()) {
                const char *id = entry->Attribute("id");
                if (id == nullptr || id[0] == '\0') continue;
                const char *label = CountryProfileDisplayName(scenario.c_str(), id);
                if (label == nullptr) label = entry->Attribute("label");
                if (label == nullptr || label[0] == '\0') continue;
                const char *alliance = entry->Attribute("alliance");
                const char *camp = entry->Attribute("campLabel");
                entries[id] = {label, alliance ? alliance : "", camp ? camp : ""};
            }
        }
        for (const auto &entry : entries) {
            const Label &label = entry.second;
            bool ambiguous = false;
            for (const auto &other : entries) if (label.name == other.second.name && label.alliance != other.second.alliance) {
                ambiguous = true;
                break;
            }
            scenarioCountryNames[entry.first] = label.name;
            if (ambiguous) scenarioCountryNames[entry.first] += "（" +
                    (label.camp.empty() ? "阵营 " + label.alliance : label.camp) + "）";
        }
    }
    const auto found = scenarioCountryNames.find(country->id);
    return found == scenarioCountryNames.end()
            ? CountryProfileDisplayName(scenario.c_str(), country->id) : found->second.c_str();
}

static const char *GetLegacyCountryDisplayName(CCountry *country) {
    if (country == nullptr) {
        return "未知国家";
    }
    const char *display = LookupCountryDisplayName(country->name);
    if (display != nullptr) {
        return display;
    }
    display = LookupCountryDisplayName(country->id);
    if (display != nullptr) {
        return display;
    }
    if (country->name[0] != '\0') {
        return country->name;
    }
    if (country->id[0] != '\0') {
        return country->id;
    }
    return "未知国家";
}

static const char *GetCountryDisplayName(CCountry *country) {
    const char *configured = ScenarioCountryDisplayName(country);
    return configured != nullptr ? configured : GetLegacyCountryDisplayName(country);
}

"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp",
        before: &[r####"#include "CountryDisplayName.h"
"####],
        after: r####"#include "CountryDisplayName.h"
#include <set>
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp",
        before: &[r####"    char name[64];
"####],
        after: r####"    std::string name;
    std::string mergeName;
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp",
        before: &[r####"    std::strncpy(row.name, GetCountryDisplayName(country), sizeof(row.name) - 1);
"####],
        after: r####"    row.name = GetCountryDisplayName(country);
    row.mergeName = GetLegacyCountryDisplayName(country);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp",
        before: &[r####"    AppendJsonEscaped(out, row.name);
"####],
        after: r####"    AppendJsonEscaped(out, row.name.c_str());
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp",
        before: &[r####"                if (rows[i].alliance == row.alliance && std::strcmp(rows[i].name, row.name) == 0) {
"####],
        after: r####"                if (rows[i].alliance == row.alliance && rows[i].mergeName == row.mergeName) {
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/AndroidOverlayBridge.cpp",
        before: &[r####"    const char *identity = GetCountryDisplayName(country);
"####],
        after: r####"    const char *identity = GetLegacyCountryDisplayName(country);
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/SelectCountry.cpp",
        before: &[r####"#include "CountrySelectNewRuntime.h"
"####],
        after: r####"#include "CountrySelectNewRuntime.h"
#include "CountryDisplayName.h"
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/SelectCountry.cpp",
        before: &[r####"            const char *label = country->Attribute("label");
"####],
        after: r####"            const char *label = CountryProfileDisplayName(fileName, id);
            if (label == nullptr) label = country->Attribute("label");
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/SelectCountry.cpp",
        before: &[r####"void RefreshCountrySelectScenario(int conquestId) {
"####],
        after: r####"void RefreshCountrySelectScenario(int conquestId) {
    ResetCountryDisplayNames();
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r####"#include "easytech.h"
"####],
        after: r####"#include "easytech.h"
#include "../CountryDisplayName.h"
"####,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/CGameManagerBasics.cpp",
        before: &[r####"void CGameManager::ClearBattle() {
"####],
        after: r####"void CGameManager::ClearBattle() {
    ResetCountryDisplayNames();
"####,
    },
];
