use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const MEDAL_LEVEL_COUNT: usize = 3;
pub const COMMANDER_RANK_COUNT: usize = 15;

pub type MedalSourceAttributes = BTreeMap<String, String>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMedalRulesFile {
    pub path: String,
    pub byte_length: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMedalRulesProject {
    pub initialized: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<CanonicalMedalRulesFile>,
    pub rules: CanonicalMedalRules,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MedalRulesProjectUpdate {
    pub import_id: String,
    pub project: CanonicalMedalRulesProject,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalMedalRules {
    pub initial_medals: u32,
    pub medals: Vec<CanonicalMedal>,
    pub commander_ranks: Vec<CanonicalCommanderRankRule>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: MedalSourceAttributes,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "id", rename_all = "camelCase", deny_unknown_fields)]
pub enum CanonicalMedal {
    Infantry {
        levels: Vec<CanonicalInfantryMedalLevel>,
        #[serde(default, rename = "sourceAttributes", alias = "source_attributes", skip_serializing_if = "BTreeMap::is_empty")]
        source_attributes: MedalSourceAttributes,
    },
    AirForce {
        levels: Vec<CanonicalAirForceMedalLevel>,
        #[serde(default, rename = "sourceAttributes", alias = "source_attributes", skip_serializing_if = "BTreeMap::is_empty")]
        source_attributes: MedalSourceAttributes,
    },
    Artillery {
        levels: Vec<CanonicalArtilleryMedalLevel>,
        #[serde(default, rename = "sourceAttributes", alias = "source_attributes", skip_serializing_if = "BTreeMap::is_empty")]
        source_attributes: MedalSourceAttributes,
    },
    Armour {
        levels: Vec<CanonicalArmourMedalLevel>,
        #[serde(default, rename = "sourceAttributes", alias = "source_attributes", skip_serializing_if = "BTreeMap::is_empty")]
        source_attributes: MedalSourceAttributes,
    },
    Navy {
        levels: Vec<CanonicalNavyMedalLevel>,
        #[serde(default, rename = "sourceAttributes", alias = "source_attributes", skip_serializing_if = "BTreeMap::is_empty")]
        source_attributes: MedalSourceAttributes,
    },
    Commerce {
        levels: Vec<CanonicalCommerceMedalLevel>,
        #[serde(default, rename = "sourceAttributes", alias = "source_attributes", skip_serializing_if = "BTreeMap::is_empty")]
        source_attributes: MedalSourceAttributes,
    },
}

macro_rules! medal_level {
    ($name:ident { $($field:ident: $ty:ty),+ $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct $name {
            pub level: u8,
            $(pub $field: $ty,)+
            #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
            pub source_attributes: MedalSourceAttributes,
        }
    };
}

medal_level!(CanonicalInfantryMedalLevel {
    infantry_upgrade: u8,
    infantry_assault: bool,
    infantry_defence: bool,
});

medal_level!(CanonicalAirForceMedalLevel {
    air_attack_bonus: u8,
    air_range_bonus: u16,
    air_no_cooldown: bool,
});

medal_level!(CanonicalArtilleryMedalLevel {
    artillery_upgrade: u8,
    rocket_upgrade: u8,
    artillery_defence: bool,
});

medal_level!(CanonicalArmourMedalLevel {
    armour_upgrade: u8,
    tank_upgrade: u8,
    heavy_tank_upgrade: u8,
});

medal_level!(CanonicalNavyMedalLevel {
    navy_land_transport: bool,
    destroyer_upgrade: u8,
    cruiser_upgrade: u8,
    battleship_upgrade: u8,
    carrier_upgrade: u8,
});

medal_level!(CanonicalCommerceMedalLevel {
    money_percent: u16,
    industry_percent: u16,
});

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanonicalCommanderRankRule {
    pub level: u8,
    pub attack: u8,
    pub defence: u8,
    pub turn_recovery: u16,
    pub instant_recovery: u16,
    pub max_hp_percentage: u16,
    pub cool_down: u8,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub source_attributes: MedalSourceAttributes,
}

impl CanonicalMedalRules {
    pub fn remake_defaults() -> Self {
        Self {
            initial_medals: 50,
            medals: vec![
                CanonicalMedal::Infantry {
                    levels: vec![
                        CanonicalInfantryMedalLevel::new(1, 1, false, false),
                        CanonicalInfantryMedalLevel::new(2, 2, false, false),
                        CanonicalInfantryMedalLevel::new(3, 2, true, true),
                    ],
                    source_attributes: MedalSourceAttributes::new(),
                },
                CanonicalMedal::AirForce {
                    levels: vec![
                        CanonicalAirForceMedalLevel::new(1, 1, 100, false),
                        CanonicalAirForceMedalLevel::new(2, 1, 100, false),
                        CanonicalAirForceMedalLevel::new(3, 1, 100, true),
                    ],
                    source_attributes: MedalSourceAttributes::new(),
                },
                CanonicalMedal::Artillery {
                    levels: vec![
                        CanonicalArtilleryMedalLevel::new(1, 1, 0, false),
                        CanonicalArtilleryMedalLevel::new(2, 1, 1, false),
                        CanonicalArtilleryMedalLevel::new(3, 1, 1, true),
                    ],
                    source_attributes: MedalSourceAttributes::new(),
                },
                CanonicalMedal::Armour {
                    levels: vec![
                        CanonicalArmourMedalLevel::new(1, 1, 0, 0),
                        CanonicalArmourMedalLevel::new(2, 1, 1, 0),
                        CanonicalArmourMedalLevel::new(3, 1, 1, 1),
                    ],
                    source_attributes: MedalSourceAttributes::new(),
                },
                CanonicalMedal::Navy {
                    levels: vec![
                        CanonicalNavyMedalLevel::new(1, true, 0, 0, 0, 0),
                        CanonicalNavyMedalLevel::new(2, true, 1, 1, 0, 0),
                        CanonicalNavyMedalLevel::new(3, true, 1, 1, 1, 1),
                    ],
                    source_attributes: MedalSourceAttributes::new(),
                },
                CanonicalMedal::Commerce {
                    levels: vec![
                        CanonicalCommerceMedalLevel::new(1, 10, 10),
                        CanonicalCommerceMedalLevel::new(2, 20, 20),
                        CanonicalCommerceMedalLevel::new(3, 30, 30),
                    ],
                    source_attributes: MedalSourceAttributes::new(),
                },
            ],
            commander_ranks: DEFAULT_COMMANDER_RANKS
                .into_iter()
                .enumerate()
                .map(|(level, values)| CanonicalCommanderRankRule {
                    level: level as u8,
                    attack: values[0] as u8,
                    defence: values[1] as u8,
                    turn_recovery: values[2],
                    instant_recovery: values[3],
                    max_hp_percentage: values[4],
                    cool_down: values[5] as u8,
                    source_attributes: MedalSourceAttributes::new(),
                })
                .collect(),
            source_attributes: MedalSourceAttributes::new(),
        }
    }
}

impl CanonicalInfantryMedalLevel {
    fn new(
        level: u8,
        infantry_upgrade: u8,
        infantry_assault: bool,
        infantry_defence: bool,
    ) -> Self {
        Self {
            level,
            infantry_upgrade,
            infantry_assault,
            infantry_defence,
            source_attributes: MedalSourceAttributes::new(),
        }
    }
}

impl CanonicalAirForceMedalLevel {
    fn new(level: u8, air_attack_bonus: u8, air_range_bonus: u16, air_no_cooldown: bool) -> Self {
        Self {
            level,
            air_attack_bonus,
            air_range_bonus,
            air_no_cooldown,
            source_attributes: MedalSourceAttributes::new(),
        }
    }
}

impl CanonicalArtilleryMedalLevel {
    fn new(level: u8, artillery_upgrade: u8, rocket_upgrade: u8, artillery_defence: bool) -> Self {
        Self {
            level,
            artillery_upgrade,
            rocket_upgrade,
            artillery_defence,
            source_attributes: MedalSourceAttributes::new(),
        }
    }
}

impl CanonicalArmourMedalLevel {
    fn new(level: u8, armour_upgrade: u8, tank_upgrade: u8, heavy_tank_upgrade: u8) -> Self {
        Self {
            level,
            armour_upgrade,
            tank_upgrade,
            heavy_tank_upgrade,
            source_attributes: MedalSourceAttributes::new(),
        }
    }
}

impl CanonicalNavyMedalLevel {
    fn new(
        level: u8,
        navy_land_transport: bool,
        destroyer_upgrade: u8,
        cruiser_upgrade: u8,
        battleship_upgrade: u8,
        carrier_upgrade: u8,
    ) -> Self {
        Self {
            level,
            navy_land_transport,
            destroyer_upgrade,
            cruiser_upgrade,
            battleship_upgrade,
            carrier_upgrade,
            source_attributes: MedalSourceAttributes::new(),
        }
    }
}

impl CanonicalCommerceMedalLevel {
    fn new(level: u8, money_percent: u16, industry_percent: u16) -> Self {
        Self {
            level,
            money_percent,
            industry_percent,
            source_attributes: MedalSourceAttributes::new(),
        }
    }
}

const DEFAULT_COMMANDER_RANKS: [[u16; 6]; COMMANDER_RANK_COUNT] = [
    [0, 0, 0, 10, 5, 4],
    [0, 0, 0, 15, 10, 4],
    [0, 0, 0, 20, 15, 4],
    [1, 0, 0, 25, 20, 4],
    [1, 0, 0, 30, 25, 4],
    [1, 0, 1, 35, 30, 3],
    [1, 1, 2, 40, 35, 3],
    [1, 1, 3, 45, 40, 3],
    [1, 1, 4, 50, 45, 3],
    [2, 1, 5, 55, 50, 3],
    [2, 1, 6, 60, 55, 2],
    [2, 1, 7, 65, 60, 2],
    [3, 1, 8, 70, 65, 2],
    [3, 1, 9, 75, 70, 2],
    [3, 2, 10, 80, 75, 2],
];
