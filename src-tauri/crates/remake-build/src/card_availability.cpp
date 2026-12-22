// conquering-editor-card-availability/v1
#include <set>
#include <sstream>

namespace {
struct EditorCardAvailability {
    bool disabled = false;
    std::set<std::string> countries;
};

static std::map<int, EditorCardAvailability> editorCardAvailability;

static void LoadEditorCardAvailability() {
    editorCardAvailability.clear();
    TiXmlDocument document(GetPath("carddef.xml", nullptr));
    if (!document.LoadFile(TIXML_ENCODING_UNKNOWN)) return;
    TiXmlElement *root = document.FirstChildElement("cards");
    if (root == nullptr) return;
    for (TiXmlElement *group = root->FirstChildElement("country"); group != nullptr;
         group = group->NextSiblingElement("country")) {
        for (TiXmlElement *card = group->FirstChildElement("card"); card != nullptr;
             card = card->NextSiblingElement("card")) {
            int id = -1;
            if (card->QueryIntAttribute("id", &id) != TIXML_SUCCESS || id < 0 || id >= 128) continue;
            const char *disabled = card->Attribute("editorDisabled");
            const char *countries = card->Attribute("editorDisabledCountries");
            if (disabled == nullptr && countries == nullptr) continue;
            EditorCardAvailability &rule = editorCardAvailability[id];
            if (disabled != nullptr && std::string(disabled) == "1") rule.disabled = true;
            if (countries != nullptr) {
                std::istringstream input(countries);
                std::string country;
                while (std::getline(input, country, ',')) {
                    if (!country.empty()) rule.countries.insert(country);
                }
            }
        }
    }
}

static bool IsEditorCardDisabled(int id, const std::string &country) {
    const auto found = editorCardAvailability.find(id);
    return found != editorCardAvailability.end() &&
           (found->second.disabled || found->second.countries.count(country) != 0);
}
}
