use super::SourcePatch;

pub(super) const PATCHES: &[SourcePatch] = &[
    SourcePatch {
        path: "app/src/main/cpp/code/CommanderPortraits.h",
        before: &[r########"void ClearCommanderPortraits();"########],
        after: r########"void ClearCommanderPortraits();
void SetArmyCommanderPortrait(CArmy *army, const char *name);
const char *GetArmyCommanderPortrait(const CArmy *army);
bool HasArmyCommanderPortrait(CArmy *army);
bool DrawArmyCommanderPanel(CArmy *army, const GUIRect &bounds);
bool HasOtherArmyCommander(CCountry *country, const CArmy *excluded);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CommanderPortraits.cpp",
        before: &[r########"std::map<std::string, std::string> countryPortraits;"########],
        after: r########"std::map<std::string, std::string> countryPortraits;
std::map<const CArmy *, std::string> armyPortraits;"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CommanderPortraits.cpp",
        before: &[r########"PortraitTexture *Texture(const PortraitInfo &portrait, bool small) {"########],
        after: r########"const PortraitInfo *ResolveArmy(CArmy *army) {
    if (!army || !army->HasCard(COMMANDER)) return nullptr;
    LoadPortraits();
    const char *name = GetArmyCommanderPortrait(army);
    auto found = name ? portraits.find(name) : portraits.end();
    return found == portraits.end() ? nullptr : &found->second;
}

PortraitTexture *Texture(const PortraitInfo &portrait, bool small) {"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CommanderPortraits.cpp",
        before: &[r########"void DrawArmyCommanderPortrait(CArmy *army, float x, float y, float scale, unsigned long color) {
    if (!army || !army->HasCard(COMMANDER)) return;
    auto portrait = Resolve(army->country);"########],
        after: r########"void SetArmyCommanderPortrait(CArmy *army, const char *name) {
    if (!army) return;
    if (!name || !*name) { armyPortraits.erase(army); return; }
    const std::string value(name);
    if (value.size() > 128 || std::any_of(value.begin(), value.end(),
            [](unsigned char c) { return c < 32 || c == 127; })) {
        armyPortraits.erase(army);
        WriteNativeLog("CommanderPortrait", "invalid army portrait identity");
        return;
    }
    armyPortraits[army] = value;
}

const char *GetArmyCommanderPortrait(const CArmy *army) {
    auto found = armyPortraits.find(army);
    return found == armyPortraits.end() ? nullptr : found->second.c_str();
}

bool HasArmyCommanderPortrait(CArmy *army) {
    const auto portrait = ResolveArmy(army);
    return portrait && Texture(*portrait, false);
}

bool DrawArmyCommanderPanel(CArmy *army, const GUIRect &bounds) {
    return Draw(ResolveArmy(army), bounds, true);
}

bool HasOtherArmyCommander(CCountry *country, const CArmy *excluded) {
    if (!country) return false;
    auto alive = [country, excluded](CArmy *army) {
        return army && army != excluded && army->country == country && army->hp > 0 && army->HasCard(COMMANDER);
    };
    for (int id : country->areaIdList) {
        CArea *area = g_Scene.GetArea(id);
        if (!area) continue;
        if (alive(area->armyDrafting) || alive(area->armyMovingIn) || alive(area->armyMovingToFront)) return true;
        for (int i = 0; i < area->armyCount; ++i) if (alive(area->GetArmy(i))) return true;
    }
    return false;
}

void DrawArmyCommanderPortrait(CArmy *army, float x, float y, float scale, unsigned long color) {
    auto portrait = ResolveArmy(army);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CommanderPortraits.cpp",
        before: &[r########"    auto fallback = entry ? nullptr : GUIElement::s_TextureRes.GetImage("general_common.png");
    if (!entry && !fallback) return;
    const float sourceW = entry ? entry->crop.w : fallback->w;
    const float sourceH = entry ? entry->crop.h : fallback->h;"########],
        after: r########"    if (!entry) return;
    const float sourceW = entry->crop.w;
    const float sourceH = entry->crop.h;"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/CommanderPortraits.cpp",
        before: &[r########"    if (entry) {
        const GUIRect &crop = entry->crop;
        ecImage image(entry->texture, crop.x, crop.y, crop.w, crop.h);
        image.SetColor(portraitColor,-1);
        image.Render4V(left,top,left+w,top,left+w,top+h,left,top+h);
    } else {
        ecImage image(fallback);
        image.SetColor(portraitColor,-1);
        image.Render4V(left,top,left+w,top,left+w,top+h,left,top+h);
    }"########],
        after: r########"    const GUIRect &crop = entry->crop;
    ecImage image(entry->texture, crop.x, crop.y, crop.w, crop.h);
    image.SetColor(portraitColor,-1);
    image.Render4V(left,top,left+w,top,left+w,top+h,left,top+h);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r########"#include "../FixedArmyMaintenance.h""########],
        after: r########"#include "../FixedArmyMaintenance.h"
#include "../CommanderPortraits.h""########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r########"    g_instanceArmyDisplayNames.erase(this);
    SetArmyInstanceId(this,nullptr);"########],
        after: r########"    g_instanceArmyDisplayNames.erase(this);
    SetArmyCommanderPortrait(this, nullptr);
    SetArmyInstanceId(this,nullptr);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/CArmy.cpp",
        before: &[r########"    g_instanceArmyDisplayNames.erase(this);
    g_instanceArmyIds.erase(this);"########],
        after: r########"    g_instanceArmyDisplayNames.erase(this);
    SetArmyCommanderPortrait(this, nullptr);
    g_instanceArmyIds.erase(this);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r########"#include "easytech.h""########],
        after: r########"#include "easytech.h"
#include "../CommanderPortraits.h""########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/LoadBattleFromXml.cpp",
        before: &[r########"    SetArmyInstanceDisplayName(army, displayName);"########],
        after: r########"    SetArmyInstanceDisplayName(army, displayName);
    SetArmyCommanderPortrait(army, armyElement->Attribute("commanderPortrait"));"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameSaveBattle2Xml.cpp",
        before: &[r########"#include "easytech.h""########],
        after: r########"#include "easytech.h"
#include "../CommanderPortraits.h""########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameSaveBattle2Xml.cpp",
        before: &[r########"                const char *displayName = GetArmyInstanceDisplayName(army_here);"########],
        after: r########"                const char *portrait = GetArmyCommanderPortrait(army_here);
                if (portrait) new_army->SetAttribute("commanderPortrait", portrait);
                const char *displayName = GetArmyInstanceDisplayName(army_here);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/basicElements/AreaArmy.cpp",
        before: &[r########"            this->country->CommanderDie();"########],
        after: r########"            if (!HasOtherArmyCommander(theArmy->country, theArmy)) theArmy->country->CommanderDie();"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GUI_2.cpp",
        before: &[r########"void GUITax::SetArea(int areaId) {
    CArea *area = g_Scene.GetArea(areaId);
    CCountry *commanderCountry = nullptr;
    if (area) for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (army && army->HasCard(COMMANDER)) { commanderCountry = army->country; break; }
    }
    this->country = nullptr;
    if (!area || !HasNamedCountryCommanderPortrait(commanderCountry)) {
        if (area) easytech_ZN6GUITax7SetAreaEi(this, areaId);
        return;
    }
    SetMoney(area->GetRealTax());
    SetIndustry(area->GetIndustry());
    this->installationType = area->installationType;
    delete this->imageCommander;
    this->imageCommander = nullptr;
    this->country = commanderCountry;
}"########],
        after: r########"static int armyCommanderPanelArea = -1;
static CArmy *AreaCommanderPortrait(int areaId) {
    CArea *area = areaId >= 0 ? g_Scene.GetArea(areaId) : nullptr;
    if (area) for (int i = 0; i < area->armyCount; ++i) {
        CArmy *army = area->GetArmy(i);
        if (HasArmyCommanderPortrait(army)) return army;
    }
    return nullptr;
}

void GUITax::SetArea(int areaId) {
    armyCommanderPanelArea = areaId;
    CArea *area = g_Scene.GetArea(areaId);
    if (area) easytech_ZN6GUITax7SetAreaEi(this, areaId);
    delete this->imageCommander;
    this->imageCommander = nullptr;
    CArmy *commander = AreaCommanderPortrait(areaId);
    this->country = commander ? commander->country : nullptr;
}"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GUI_2.cpp",
        before: &[r########"    const bool namedPortrait = HasNamedCountryCommanderPortrait(this->country);"########],
        after: r########"    CArmy *commander = AreaCommanderPortrait(armyCommanderPanelArea);
    this->country = commander ? commander->country : nullptr;
    const bool namedPortrait = commander != nullptr;"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/GUI_2.cpp",
        before: &[r########"        const bool drawn = namedPortrait && DrawCountryCommanderPortrait(this->country,
                {Rect.x + 1, Rect.y + 61, 65, 51}, true);"########],
        after: r########"        const bool drawn = namedPortrait && DrawArmyCommanderPanel(commander,
                {Rect.x + 1, Rect.y + 61, 65, 51});"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"#include "../MapSaveVersion.h""########],
        after: r########"#include "../MapSaveVersion.h"
#include "../CommanderPortraits.h""########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"static const int ARMY_INSTANCE_SAVE_VERSION = 6;"########],
        after: r########"static const int ARMY_INSTANCE_SAVE_VERSION = 7;"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"static const int ARMY_INSTANCE_EMBEDDED_VERSION = 5;"########],
        after: r########"static const int ARMY_INSTANCE_EMBEDDED_VERSION = 6;"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"struct ArmyInstanceOverrideSave : ArmyInstanceOverrideSaveLegacyV5 {
    int maintenanceMoney = -1;
    int maintenanceIndustry = -1;
};"########],
        after: r########"struct ArmyInstanceOverrideSaveLegacyV6 : ArmyInstanceOverrideSaveLegacyV5 {
    int maintenanceMoney = -1;
    int maintenanceIndustry = -1;
};

struct ArmyInstanceOverrideSave : ArmyInstanceOverrideSaveLegacyV6 {
    char commanderPortrait[129]{};
};"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"static_assert(sizeof(ArmyInstanceOverrideSave) == 376, "army maintenance extension ABI changed");"########],
        after: r########"static_assert(sizeof(ArmyInstanceOverrideSaveLegacyV6) == 376, "army maintenance extension ABI changed");
static_assert(sizeof(ArmyInstanceOverrideSave) == 508, "army portrait extension ABI changed");"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"static std::vector<unsigned char> EncodeArmyInstanceOverrides(bool &extended) {
    extended = false;
    for (const auto &item : g_pendingArmyInstanceOverrides)
        extended = extended || item.maintenanceMoney >= 0 || item.maintenanceIndustry >= 0;
    const size_t stride = extended ? sizeof(ArmyInstanceOverrideSave) : sizeof(ArmyInstanceOverrideSaveLegacyV5);"########],
        after: r########"static std::vector<unsigned char> EncodeArmyInstanceOverrides(int &version) {
    version = 5;
    for (const auto &item : g_pendingArmyInstanceOverrides) {
        if (item.maintenanceMoney >= 0 || item.maintenanceIndustry >= 0) version = std::max(version, 6);
        if (item.commanderPortrait[0]) version = ARMY_INSTANCE_SAVE_VERSION;
    }
    const size_t stride = version == 5 ? sizeof(ArmyInstanceOverrideSaveLegacyV5)
        : version == 6 ? sizeof(ArmyInstanceOverrideSaveLegacyV6) : sizeof(ArmyInstanceOverrideSave);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"        && GameSave::Terminated(item.unitType) && item.unitType[0] != '\0';"########],
        after: r########"        && GameSave::Terminated(item.commanderPortrait)
        && GameSave::Terminated(item.unitType) && item.unitType[0] != '\0';"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"    g_pendingArmyInstanceOverrides.push_back(item);"########],
        after: r########"    const char *portrait = GetArmyCommanderPortrait(army);
    if (portrait) ::snprintf(item.commanderPortrait, sizeof(item.commanderPortrait), "%s", portrait);
    g_pendingArmyInstanceOverrides.push_back(item);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"    bool extended = false;
    const auto encoded = EncodeArmyInstanceOverrides(extended);
    header.version = extended ? ARMY_INSTANCE_SAVE_VERSION : 5;"########],
        after: r########"    int version = 5;
    const auto encoded = EncodeArmyInstanceOverrides(version);
    header.version = version;"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"    bool extended = false;
    const auto encoded = EncodeArmyInstanceOverrides(extended);
    header.version = extended ? ARMY_INSTANCE_EMBEDDED_VERSION : 4;"########],
        after: r########"    int version = 5;
    const auto encoded = EncodeArmyInstanceOverrides(version);
    header.version = version - 1;"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"        (header.version != ARMY_INSTANCE_EMBEDDED_VERSION && header.version != 4 && header.version != 3 && header.version != 2"########],
        after: r########"        (header.version != ARMY_INSTANCE_EMBEDDED_VERSION && header.version != 5 && header.version != 4 && header.version != 3 && header.version != 2"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"    } else {
        std::vector<ArmyInstanceOverrideSave> items(header.count);"########],
        after: r########"    } else if (header.version == 5) {
        std::vector<ArmyInstanceOverrideSaveLegacyV6> items(header.count);
        const size_t byteCount = sizeof(ArmyInstanceOverrideSaveLegacyV6) * items.size();
        if (byteCount && !file->Read(items.data(), byteCount)) return false;
        if (ArmyInstanceOverrideChecksumBytes(items.data(), byteCount) != header.checksum) return false;
        for (const auto &old : items) {
            ArmyInstanceOverrideSave item{};
            static_cast<ArmyInstanceOverrideSaveLegacyV6 &>(item) = old;
            if (!ValidArmyInstanceOverride(item)
                || !g_loadedArmyInstanceOverrides.emplace(std::make_pair(item.areaId, item.armyIndex), item).second) {
                g_loadedArmyInstanceOverrides.clear();
                return false;
            }
        }
    } else {
        std::vector<ArmyInstanceOverrideSave> items(header.count);"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"        (header.version != ARMY_INSTANCE_SAVE_VERSION && header.version != 5 && header.version != 4 && header.version != 3"########],
        after: r########"        (header.version != ARMY_INSTANCE_SAVE_VERSION && header.version != 6 && header.version != 5 && header.version != 4 && header.version != 3"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"            if (!file.Read(&item, header.version == 5 ? sizeof(ArmyInstanceOverrideSaveLegacyV5) : sizeof(item))) {"########],
        after: r########"            const size_t stride = header.version == 5 ? sizeof(ArmyInstanceOverrideSaveLegacyV5)
                : header.version == 6 ? sizeof(ArmyInstanceOverrideSaveLegacyV6) : sizeof(item);
            if (!file.Read(&item, stride)) {"########,
    },
    SourcePatch {
        path: "app/src/main/cpp/code/gameStagesBehaviors/GameLoadSave.cpp",
        before: &[r########"    SetArmyInstanceDisplayName(army, item.displayName);"########],
        after: r########"    SetArmyInstanceDisplayName(army, item.displayName);
    SetArmyCommanderPortrait(army, item.commanderPortrait);"########,
    },
];

