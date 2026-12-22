use std::{collections::BTreeMap, fmt};

use serde::{
    de::{self, MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalScenario {
    pub id: String,
    pub file_name: String,
    pub mode: CanonicalScenarioMode,
    pub map_id: u32,
    pub areas_enable: Option<String>,
    pub world_wrap: bool,
    #[serde(default)]
    pub stable_army_ids: bool,
    #[serde(default)]
    pub rule_inheritance: CanonicalScenarioRuleInheritance,
    #[serde(default)]
    pub maintenance: CanonicalScenarioMaintenanceRules,
    #[serde(default)]
    pub tax_rules: CanonicalScenarioTaxRules,
    #[serde(default)]
    pub dialogues: Vec<CanonicalBattleDialogue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diplomacy: Option<CanonicalDiplomacyRules>,
    pub countries: Vec<CanonicalScenarioCountry>,
    pub areas: BTreeMap<u32, CanonicalScenarioArea>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalScenarioRuleInheritance {
    pub world_wrap: bool,
    pub maintenance_money: bool,
    pub maintenance_industry: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalScenarioGlobalRules {
    pub world_wrap: bool,
    pub maintenance_money_enabled: bool,
    pub maintenance_money_rate: u8,
    pub maintenance_industry_enabled: bool,
    pub maintenance_industry_rate: u8,
}

impl Default for CanonicalScenarioGlobalRules {
    fn default() -> Self {
        Self {
            world_wrap: false,
            maintenance_money_enabled: false,
            maintenance_money_rate: 10,
            maintenance_industry_enabled: false,
            maintenance_industry_rate: 10,
        }
    }
}

impl Default for CanonicalScenarioRuleInheritance {
    fn default() -> Self {
        Self {
            world_wrap: true,
            maintenance_money: true,
            maintenance_industry: true,
        }
    }
}



#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalScenarioTaxRules {
    pub mode: CanonicalScenarioTaxMode,
    #[serde(default, deserialize_with = "deserialize_scenario_tax_overrides")]
    pub overrides: BTreeMap<u32, CanonicalScenarioTaxOverride>,
}

fn deserialize_scenario_tax_overrides<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<u32, CanonicalScenarioTaxOverride>, D::Error>
where
    D: Deserializer<'de>,
{
    struct ScenarioTaxOverridesVisitor;

    impl<'de> Visitor<'de> for ScenarioTaxOverridesVisitor {
        type Value = BTreeMap<u32, CanonicalScenarioTaxOverride>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("以规范十进制地块 ID 为键的剧本收入覆盖对象")
        }

        fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut result = BTreeMap::new();
            while let Some(key) = access.next_key::<String>()? {
                let area_id = key
                    .parse::<u32>()
                    .map_err(|_| de::Error::custom(format!("无效地块 ID 键 {key}")))?;
                if key != area_id.to_string() {
                    return Err(de::Error::custom(format!("非规范地块 ID 键 {key}")));
                }
                let value = access.next_value::<CanonicalScenarioTaxOverride>()?;
                if result.insert(area_id, value).is_some() {
                    return Err(de::Error::custom(format!("重复地块 ID 键 {key}")));
                }
            }
            Ok(result)
        }
    }

    deserializer.deserialize_map(ScenarioTaxOverridesVisitor)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalScenarioTaxMode {
    #[default]
    Shared,
    Independent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalScenarioTaxOverride {
    pub area_type: Option<crate::CanonicalAreaType>,
    pub tax: Option<i32>,
    pub industry: Option<i32>,
    #[serde(default)]
    pub source_attributes: BTreeMap<String, String>,
}






#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalScenarioMaintenanceRules {
    pub money_enabled: bool,
    pub money_rate: u8,
    pub industry_enabled: bool,
    pub industry_rate: u8,
}

impl Default for CanonicalScenarioMaintenanceRules {
    fn default() -> Self {
        Self {
            money_enabled: false,
            money_rate: 10,
            industry_enabled: false,
            industry_rate: 10,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScenarioWorldWrapEligibilityReason {
    Eligible,
    MapIdUnsupported,
    MissingAreasEnableReference,
    UnsafeAreasEnableReference,
    AreasEnableNameTooLong,
    AreasEnableFileMissing,
    MapAreaFileMissing,
    AreaCountMismatch,
    DisabledAreas,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioWorldWrapEligibility {
    pub eligible: bool,
    pub reason: ScenarioWorldWrapEligibilityReason,
    pub map_id: u32,
    pub areas_enable: Option<String>,
    pub area_count: Option<u32>,
    pub enabled_area_count: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioAreaEnableState {
    pub file_name: String,
    pub area_count: u32,
    pub enabled_area_count: u32,
    pub enabled_areas: Vec<bool>,
}

impl ScenarioAreaEnableState {
    pub fn is_enabled(&self, area_id: u32) -> Option<bool> {
        self.enabled_areas.get(area_id as usize).copied()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalBattleDialogue {
    pub commander: String,
    pub text: Option<String>,
    pub index: u32,
    pub at_round: u32,
    pub left: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalDiplomacyRules {
    pub enabled: bool,
    pub allow_allied_attack: bool,
    pub betrayal_policy: CanonicalDiplomacyBetrayalPolicy,
    #[serde(default)]
    pub allow_allied_occupation: bool,
    #[serde(default = "default_diplomacy_betrayal_policy")]
    pub allied_occupation_policy: CanonicalDiplomacyBetrayalPolicy,
    #[serde(default)]
    pub relations: Vec<CanonicalDiplomacyRelation>,
}

fn default_diplomacy_betrayal_policy() -> CanonicalDiplomacyBetrayalPolicy {
    CanonicalDiplomacyBetrayalPolicy::War
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalDiplomacyRelation {
    pub from: String,
    pub to: String,
    pub state: CanonicalDiplomacyRelationState,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalDiplomacyRelationState {
    War,
    Peace,
    Alliance,
}

impl CanonicalDiplomacyRelationState {
    pub fn as_xml_str(self) -> &'static str {
        match self {
            Self::War => "war",
            Self::Peace => "peace",
            Self::Alliance => "alliance",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalDiplomacyBetrayalPolicy {
    War,
    None,
}

impl CanonicalDiplomacyBetrayalPolicy {
    pub fn as_xml_str(self) -> &'static str {
        match self {
            Self::War => "war",
            Self::None => "none",
        }
    }
}

impl CanonicalScenario {
    pub fn army_count(&self) -> usize {
        self.areas.values().map(|area| area.armies.len()).sum()
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalScenarioMode {
    Conquest,
    Battle,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalScenarioCountry {
    pub id: String,
    pub name: String,
    pub label: String,
    pub commander: String,
    pub ai: String,
    #[serde(default)]
    pub control_mode: String,
    pub defeated: String,
    pub tax_factor: String,
    pub money: String,
    pub industry: String,
    pub tech_level: String,
    pub alliance: String,
    pub red: String,
    pub green: String,
    pub blue: String,
    pub alpha: String,
}

impl CanonicalScenarioCountry {
    pub fn default_for(id: impl Into<String>) -> Self {
        let id = id.into();
        Self {
            name: id.clone(),
            id,
            label: String::new(),
            commander: "common3".into(),
            ai: "1".into(),
            control_mode: String::new(),
            defeated: "land".into(),
            tax_factor: "1.000000".into(),
            money: "0".into(),
            industry: "0".into(),
            tech_level: "1".into(),
            alliance: "n".into(),
            red: "255".into(),
            green: "255".into(),
            blue: "255".into(),
            alpha: "255".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalScenarioArea {
    pub id: u32,
    pub country_id: String,
    pub construction: CanonicalConstruction,
    pub installation: CanonicalInstallation,
    pub armies: Vec<CanonicalScenarioArmy>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalConstruction {
    pub kind: CanonicalConstructionKind,
    pub level: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalConstructionKind {
    None,
    City,
    Industry,
    Airport,
}

impl CanonicalConstructionKind {
    pub fn as_xml_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::City => "city",
            Self::Industry => "industry",
            Self::Airport => "airport",
        }
    }

    pub fn maximum_level(self) -> u8 {
        match self {
            Self::None => 0,
            Self::City | Self::Industry => 10,
            Self::Airport => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalInstallation {
    None,
    Fort,
    Entrenchment,
    Antiaircraft,
    Radar,
}

impl CanonicalInstallation {
    pub fn as_xml_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Fort => "fort",
            Self::Entrenchment => "entrenchment",
            Self::Antiaircraft => "antiaircraft",
            Self::Radar => "radar",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalScenarioArmy {
    pub instance_id: String,
    pub unit_type: String,
    #[serde(default)]
    pub display_name: Option<String>,
    pub level: u8,
    pub cards: u32,
    pub strength: Option<u32>,
    pub hp: Option<u32>,
    pub max_hp: Option<u32>,
    pub movement: Option<u8>,
    pub min_attack: Option<u32>,
    pub max_attack: Option<u32>,
    pub exp: Option<u32>,
    pub active: Option<bool>,
    pub direction: Option<i8>,
    pub morale: Option<u8>,
    pub morale_up_turn: Option<u8>,
    pub source_attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioAreaObjectState {
    pub construction: CanonicalConstruction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_building: Option<ScenarioResourceBuildingSelection>,
    pub installation: CanonicalInstallation,
    pub armies: Vec<ScenarioArmyDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioResourceBuildingSelection { pub building: String, pub level: u8 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ScenarioAreaBatchOperation {
    ClearObjects {
        #[serde(rename = "areaIds")]
        area_ids: Vec<u32>,
        armies: bool,
        cities: bool,
        buildings: bool,
        installations: bool,
    },
    SetConstruction {
        #[serde(rename = "areaIds")]
        area_ids: Vec<u32>,
        construction: CanonicalConstruction,
    },
    SetInstallation {
        #[serde(rename = "areaIds")]
        area_ids: Vec<u32>,
        installation: CanonicalInstallation,
    },
    PlaceArmies {
        placements: Vec<ScenarioArmyPlacement>,
    },
    MoveArmy {
        #[serde(rename = "sourceAreaId")]
        source_area_id: u32,
        #[serde(rename = "sourceArmyIndex")]
        source_army_index: u32,
        #[serde(rename = "targetAreaId")]
        target_area_id: u32,
    },
    MoveArmies {
        #[serde(rename = "sourceAreaId")]
        source_area_id: u32,
        #[serde(rename = "sourceArmyInstanceIds")]
        source_army_instance_ids: Vec<String>,
        #[serde(rename = "targetAreaId")]
        target_area_id: u32,
    },
    ClearArmies,
    ClearBuildings,
    ClearInstallations,
    SetEnabled {
        enabled: bool,
        #[serde(rename = "areaIds", default, skip_serializing_if = "Option::is_none")]
        area_ids: Option<Vec<u32>>,
    },
    ClearOwnership,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioArmyPlacement {
    pub area_id: u32,
    pub army: ScenarioArmyDraft,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioArmyDraft {
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commander_portrait: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absolute_hp: Option<bool>,
    pub unit_type: String,
    #[serde(default)]
    pub display_name: Option<String>,
    pub level: u8,
    pub cards: u32,
    pub strength: Option<u32>,
    pub hp: Option<u32>,
    pub max_hp: Option<u32>,
    pub movement: Option<u8>,
    pub min_attack: Option<u32>,
    pub max_attack: Option<u32>,
    pub exp: Option<u32>,
    pub active: Option<bool>,
    pub direction: Option<i8>,
    pub morale: Option<u8>,
    pub morale_up_turn: Option<u8>,
}

pub fn valid_army_instance_identity(value: &str) -> bool {
    if value.is_empty() || value.len() > 64 || !value.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) { return false; }
    if !value.starts_with("area:") { return true; }
    let parts = value.split(':').collect::<Vec<_>>();
    parts.len() == 4 && parts[0] == "area" && parts[2] == "army"
        && parts[1].parse::<u32>().is_ok_and(|id| parts[1] == id.to_string())
        && parts[3].parse::<u32>().is_ok_and(|index| parts[3] == index.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioAreaUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub area: CanonicalScenarioArea,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioAreaRemoval {
    pub import_id: String,
    pub scenario_id: String,
    pub area_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioAreaEnableUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub area_id: u32,
    pub enabled: bool,
    pub enabled_area_count: u32,
    pub eligibility: ScenarioWorldWrapEligibility,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioCountryRosterUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub countries: Vec<CanonicalScenarioCountry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioDialogueUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub dialogues: Vec<CanonicalBattleDialogue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioDiplomacyUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub diplomacy: Option<CanonicalDiplomacyRules>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioWorldWrapUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub enabled: bool,
    pub rule_inheritance: CanonicalScenarioRuleInheritance,
    pub eligibility: ScenarioWorldWrapEligibility,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioMaintenanceUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub maintenance: CanonicalScenarioMaintenanceRules,
    pub rule_inheritance: CanonicalScenarioRuleInheritance,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScenarioTaxUpdate {
    pub import_id: String,
    pub scenario_id: String,
    pub tax_rules: CanonicalScenarioTaxRules,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ScenarioCountryStructureChange {
    Add {
        country: Box<CanonicalScenarioCountry>,
    },
    Rename {
        #[serde(rename = "countryId")]
        country_id: String,
        country: Box<CanonicalScenarioCountry>,
    },
    Remove {
        #[serde(rename = "countryId")]
        country_id: String,
        #[serde(rename = "clearOwnedAreas")]
        clear_owned_areas: bool,
    },
    RemoveAndReassign {
        #[serde(rename = "countryId")]
        country_id: String,
        #[serde(rename = "replacementCountryId")]
        replacement_country_id: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CountryReferenceKind {
    ScenarioCountry,
    ScenarioAreaOwnership,
    SharedScenarioIdentity,
    EventTrigger,
    EventCondition,
    EventAction,
    EventChoiceAction,
    ArmyDefinitionGroup,
    CardDefinitionGroup,
    FlagAtlasSprite,
    CountrySelectionSprite,
    ArmyAtlasSprite,
    ArmyVisualFile,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum CountryReferenceDisposition {
    Create,
    Update,
    Clear,
    Remove,
    Reuse,
    Preserve,
    Blocked,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CountryReferenceImpact {
    pub kind: CountryReferenceKind,
    pub resource_id: String,
    pub relative_path: String,
    pub locator: String,
    pub value: String,
    pub count: u32,
    pub disposition: CountryReferenceDisposition,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScenarioCountryStructurePlan {
    pub import_id: String,
    pub scenario_id: String,
    pub revision: u64,
    pub change: ScenarioCountryStructureChange,
    pub blocked: bool,
    pub impacts: Vec<CountryReferenceImpact>,
    pub issues: Vec<crate::ValidationIssue>,
}
pub fn is_custom_alliance_code(value: &str) -> bool {
    value.len() == 7 && value.starts_with('x')
        && value.as_bytes()[1..].iter().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte))
}

pub fn is_numeric_alliance_code(value: &str) -> bool {
    !value.is_empty()
        && (value == "0" || !value.starts_with('0'))
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value.parse::<i32>().is_ok()
}
