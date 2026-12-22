use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardDefinitionIdentity {
    pub country_id: String,
    pub id: String,
    pub related_army_id: String,
    pub name: String,
}

impl CardDefinitionIdentity {
    pub fn new(
        country_id: impl Into<String>,
        id: impl Into<String>,
        related_army_id: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            country_id: country_id.into(),
            id: id.into(),
            related_army_id: related_army_id.into(),
            name: name.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardDefinition {
    pub id: String,
    pub name: String,
    pub title: String,
    pub card_type: String,
    pub price: String,
    pub industry: String,
    pub round: String,
    pub tech: String,
    pub related_army_id: String,
    pub max_times: String,
    pub intro: String,
    pub image: String,
    pub base_image: String,
    pub intro_image: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    #[serde(default)]
    pub extensions_present: bool,
}

impl CanonicalCardDefinition {
    pub fn identity(&self, country_id: impl Into<String>) -> CardDefinitionIdentity {
        CardDefinitionIdentity::new(country_id, &self.id, &self.related_army_id, &self.name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardDefinitionPlacement {
    pub country_id: String,
    pub definition: CanonicalCardDefinition,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardDefinitionGroup {
    pub country_id: String,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    #[serde(default)]
    pub definitions: Vec<CanonicalCardDefinition>,
    #[serde(default)]
    pub extensions_present: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCardDefinitionCatalog {
    pub file_name: String,
    pub groups: Vec<CanonicalCardDefinitionGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CardDefinitionUpdate {
    pub import_id: String,
    pub catalog: CanonicalCardDefinitionCatalog,
}
