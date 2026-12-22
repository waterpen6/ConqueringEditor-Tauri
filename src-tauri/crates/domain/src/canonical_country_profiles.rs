use serde::{Deserialize, Serialize};

use crate::CanonicalScenarioCountry;

pub const COUNTRY_PROFILE_SCHEMA_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "camelCase")]
pub enum CountryProfileField {
    Name,
    Label,
    Commander,
    Ai,
    ControlMode,
    Defeated,
    TaxFactor,
    Money,
    Industry,
    TechLevel,
    Alliance,
    Red,
    Green,
    Blue,
    Alpha,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountryProfile {
    pub display_name: String,
    pub country: CanonicalScenarioCountry,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountryScenarioOverride {
    pub scenario_file_name: String,
    pub country_id: String,
    #[serde(default)]
    pub fields: Vec<CountryProfileField>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCountryProfileProject {
    pub initialized: bool,
    pub version: u16,
    #[serde(default)]
    pub profiles: Vec<CanonicalCountryProfile>,
    #[serde(default)]
    pub scenario_overrides: Vec<CanonicalCountryScenarioOverride>,
}

impl Default for CanonicalCountryProfileProject {
    fn default() -> Self {
        Self {
            initialized: false,
            version: COUNTRY_PROFILE_SCHEMA_VERSION,
            profiles: Vec::new(),
            scenario_overrides: Vec::new(),
        }
    }
}

impl CanonicalCountryProfileProject {
    pub fn country_after_profile_edit(&self, before: &Self, file_name: &str, country: &CanonicalScenarioCountry) -> CanonicalScenarioCountry {
        let mut result = self.effective_country(file_name, country);
        if result.alliance == country.alliance {
            return result;
        }
        let previously_overridden = before.scenario_overrides.iter().any(|entry|
            entry.country_id == country.id && entry.scenario_file_name.eq_ignore_ascii_case(file_name)
                && entry.fields.contains(&CountryProfileField::Alliance));
        
        
        let inherited_default_changed = before.profiles.iter().find(|profile| profile.country.id == country.id)
            .is_some_and(|profile| profile.country.alliance == country.alliance && profile.country.alliance != result.alliance);
        if !previously_overridden && !inherited_default_changed {
            result.alliance.clone_from(&country.alliance);
        }
        result
    }

    pub fn effective_country(&self, file_name: &str, country: &CanonicalScenarioCountry) -> CanonicalScenarioCountry {
        let Some(profile) = self.profiles.iter().find(|profile| profile.country.id == country.id) else {
            return country.clone();
        };
        let mut effective = profile.country.clone();
        if let Some(overrides) = self.scenario_overrides.iter().find(|entry|
            entry.country_id == country.id && entry.scenario_file_name.eq_ignore_ascii_case(file_name)) {
            for field in &overrides.fields {
                let (target, source) = match field {
                    CountryProfileField::Name => (&mut effective.name, &country.name),
                    CountryProfileField::Label => (&mut effective.label, &country.label),
                    CountryProfileField::Commander => (&mut effective.commander, &country.commander),
                    CountryProfileField::Ai => (&mut effective.ai, &country.ai),
                    CountryProfileField::ControlMode => (&mut effective.control_mode, &country.control_mode),
                    CountryProfileField::Defeated => (&mut effective.defeated, &country.defeated),
                    CountryProfileField::TaxFactor => (&mut effective.tax_factor, &country.tax_factor),
                    CountryProfileField::Money => (&mut effective.money, &country.money),
                    CountryProfileField::Industry => (&mut effective.industry, &country.industry),
                    CountryProfileField::TechLevel => (&mut effective.tech_level, &country.tech_level),
                    CountryProfileField::Alliance => (&mut effective.alliance, &country.alliance),
                    CountryProfileField::Red => (&mut effective.red, &country.red),
                    CountryProfileField::Green => (&mut effective.green, &country.green),
                    CountryProfileField::Blue => (&mut effective.blue, &country.blue),
                    CountryProfileField::Alpha => (&mut effective.alpha, &country.alpha),
                };
                target.clone_from(source);
            }
        }
        effective
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CountryProfileProjectUpdate {
    pub import_id: String,
    pub project: CanonicalCountryProfileProject,
}
