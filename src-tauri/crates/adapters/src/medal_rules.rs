use std::{collections::BTreeSet, fs, io::Cursor, path::Path};

use domain::{
    CanonicalAirForceMedalLevel, CanonicalArmourMedalLevel, CanonicalArtilleryMedalLevel,
    CanonicalCommanderRankRule, CanonicalCommerceMedalLevel, CanonicalInfantryMedalLevel,
    CanonicalMedal, CanonicalMedalRules, CanonicalMedalRulesFile, CanonicalMedalRulesProject,
    CanonicalNavyMedalLevel, CommandError, MedalSourceAttributes, COMMANDER_RANK_COUNT,
    MEDAL_LEVEL_COUNT,
};
use quick_xml::{
    events::{BytesDecl, BytesEnd, BytesStart, Event},
    Reader, Writer, XmlVersion,
};
use sha2::{Digest, Sha256};

pub const MEDAL_RULES_FILE: &str = "medalrules.xml";
const MAX_MEDAL_RULES_BYTES: u64 = 1_048_576;
const MAX_XML_EVENTS: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedMedalRules {
    pub bytes: Vec<u8>,
    pub project: CanonicalMedalRulesProject,
}

pub fn inspect_medal_rules(root: &Path) -> Result<CanonicalMedalRulesProject, CommandError> {
    let path = root.join(MEDAL_RULES_FILE);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(CanonicalMedalRulesProject {
                initialized: false,
                file: None,
                rules: CanonicalMedalRules::remake_defaults(),
            });
        }
        Err(error) => {
            return Err(invalid(format!(
                "无法读取 {} 文件身份：{error}",
                path.display()
            )));
        }
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(invalid("medalrules.xml 必须是非符号链接普通文件"));
    }
    if metadata.len() == 0 || metadata.len() > MAX_MEDAL_RULES_BYTES {
        return Err(invalid(format!(
            "medalrules.xml 大小必须为 1 到 {MAX_MEDAL_RULES_BYTES} 字节"
        )));
    }
    let bytes = fs::read(&path)
        .map_err(|error| invalid(format!("无法读取 {}：{error}", path.display())))?;
    let rules = parse_medal_rules(&bytes)?;
    Ok(project_for_bytes(rules, &bytes))
}

pub fn generate_medal_rules(
    rules: &CanonicalMedalRules,
) -> Result<GeneratedMedalRules, CommandError> {
    validate_medal_rules(rules)?;
    let bytes = encode_medal_rules(rules)?;
    let parsed = parse_medal_rules(&bytes)?;
    if &parsed != rules {
        return Err(invalid("medalrules.xml 编码后重新解析的领域值与输入不一致"));
    }
    Ok(GeneratedMedalRules {
        project: project_for_bytes(parsed, &bytes),
        bytes,
    })
}

pub fn read_verified_medal_rules_file(
    root: &Path,
    expected: &CanonicalMedalRulesProject,
) -> Result<Option<Vec<u8>>, CommandError> {
    let actual = inspect_medal_rules(root)?;
    if &actual != expected {
        return Err(invalid("medalrules.xml 的磁盘内容与受控资源身份不一致"));
    }
    if !actual.initialized {
        return Ok(None);
    }
    fs::read(root.join(MEDAL_RULES_FILE))
        .map(Some)
        .map_err(|error| invalid(format!("无法读取已复检 medalrules.xml：{error}")))
}

pub fn validate_medal_rules(rules: &CanonicalMedalRules) -> Result<(), CommandError> {
    if rules.initial_medals > 999_999 {
        return Err(field_error(
            "initialMedals",
            "新档初始勋章必须在 0 到 999999 之间",
        ));
    }
    validate_source_attributes(&rules.source_attributes, &["initialMedals"], "medalRules")?;
    if rules.medals.len() != 6 {
        return Err(field_error("medals", "勋章规则必须精确包含六类勋章"));
    }

    for (index, medal) in rules.medals.iter().enumerate() {
        match (index, medal) {
            (
                0,
                CanonicalMedal::Infantry {
                    levels,
                    source_attributes,
                },
            ) => {
                validate_source_attributes(source_attributes, &["id"], "infantry")?;
                validate_levels(levels, |rule| rule.level, "infantry")?;
                for rule in levels {
                    if rule.infantry_upgrade > 5 {
                        return Err(range_error("infantryUpgrade", 0, 5));
                    }
                    validate_source_attributes(
                        &rule.source_attributes,
                        &[
                            "value",
                            "infantryUpgrade",
                            "infantryAssault",
                            "infantryDefence",
                        ],
                        "infantry level",
                    )?;
                }
            }
            (
                1,
                CanonicalMedal::AirForce {
                    levels,
                    source_attributes,
                },
            ) => {
                validate_source_attributes(source_attributes, &["id"], "airForce")?;
                validate_levels(levels, |rule| rule.level, "airForce")?;
                for rule in levels {
                    if rule.air_attack_bonus > 20 {
                        return Err(range_error("airAttackBonus", 0, 20));
                    }
                    if rule.air_range_bonus > 2_000 {
                        return Err(range_error("airRangeBonus", 0, 2_000));
                    }
                    validate_source_attributes(
                        &rule.source_attributes,
                        &["value", "airAttackBonus", "airRangeBonus", "airNoCooldown"],
                        "airForce level",
                    )?;
                }
            }
            (
                2,
                CanonicalMedal::Artillery {
                    levels,
                    source_attributes,
                },
            ) => {
                validate_source_attributes(source_attributes, &["id"], "artillery")?;
                validate_levels(levels, |rule| rule.level, "artillery")?;
                for rule in levels {
                    if rule.artillery_upgrade > 5 {
                        return Err(range_error("artilleryUpgrade", 0, 5));
                    }
                    if rule.rocket_upgrade > 5 {
                        return Err(range_error("rocketUpgrade", 0, 5));
                    }
                    validate_source_attributes(
                        &rule.source_attributes,
                        &[
                            "value",
                            "artilleryUpgrade",
                            "rocketUpgrade",
                            "artilleryDefence",
                        ],
                        "artillery level",
                    )?;
                }
            }
            (
                3,
                CanonicalMedal::Armour {
                    levels,
                    source_attributes,
                },
            ) => {
                validate_source_attributes(source_attributes, &["id"], "armour")?;
                validate_levels(levels, |rule| rule.level, "armour")?;
                for rule in levels {
                    if rule.armour_upgrade > 5 {
                        return Err(range_error("armourUpgrade", 0, 5));
                    }
                    if rule.tank_upgrade > 5 {
                        return Err(range_error("tankUpgrade", 0, 5));
                    }
                    if rule.heavy_tank_upgrade > 5 {
                        return Err(range_error("heavyTankUpgrade", 0, 5));
                    }
                    validate_source_attributes(
                        &rule.source_attributes,
                        &["value", "armourUpgrade", "tankUpgrade", "heavyTankUpgrade"],
                        "armour level",
                    )?;
                }
            }
            (
                4,
                CanonicalMedal::Navy {
                    levels,
                    source_attributes,
                },
            ) => {
                validate_source_attributes(source_attributes, &["id"], "navy")?;
                validate_levels(levels, |rule| rule.level, "navy")?;
                for rule in levels {
                    for (field, value) in [
                        ("destroyerUpgrade", rule.destroyer_upgrade),
                        ("cruiserUpgrade", rule.cruiser_upgrade),
                        ("battleshipUpgrade", rule.battleship_upgrade),
                        ("carrierUpgrade", rule.carrier_upgrade),
                    ] {
                        if value > 5 {
                            return Err(range_error(field, 0, 5));
                        }
                    }
                    validate_source_attributes(
                        &rule.source_attributes,
                        &[
                            "value",
                            "navyLandTransport",
                            "destroyerUpgrade",
                            "cruiserUpgrade",
                            "battleshipUpgrade",
                            "carrierUpgrade",
                        ],
                        "navy level",
                    )?;
                }
            }
            (
                5,
                CanonicalMedal::Commerce {
                    levels,
                    source_attributes,
                },
            ) => {
                validate_source_attributes(source_attributes, &["id"], "commerce")?;
                validate_levels(levels, |rule| rule.level, "commerce")?;
                for rule in levels {
                    if rule.money_percent > 500 {
                        return Err(range_error("moneyPercent", 0, 500));
                    }
                    if rule.industry_percent > 500 {
                        return Err(range_error("industryPercent", 0, 500));
                    }
                    validate_source_attributes(
                        &rule.source_attributes,
                        &["value", "moneyPercent", "industryPercent"],
                        "commerce level",
                    )?;
                }
            }
            _ => {
                return Err(field_error(
                    "medals",
                    "六类勋章必须按 infantry、airForce、artillery、armour、navy、commerce 排列",
                ));
            }
        }
    }

    if rules.commander_ranks.len() != COMMANDER_RANK_COUNT {
        return Err(field_error(
            "commanderRanks",
            "指挥官军衔规则必须精确包含 0 到 14 级",
        ));
    }
    for (level, rule) in rules.commander_ranks.iter().enumerate() {
        if rule.level as usize != level {
            return Err(field_error(
                "commanderRanks",
                "指挥官军衔等级必须按 0 到 14 连续排列",
            ));
        }
        if rule.attack > 20 {
            return Err(range_error("attack", 0, 20));
        }
        if rule.defence > 20 {
            return Err(range_error("defence", 0, 20));
        }
        if rule.turn_recovery > 9_999 {
            return Err(range_error("turnRecovery", 0, 9_999));
        }
        if rule.instant_recovery > 9_999 {
            return Err(range_error("instantRecovery", 0, 9_999));
        }
        if rule.max_hp_percentage > 500 {
            return Err(range_error("maxHpPercentage", 0, 500));
        }
        if rule.cool_down > 99 {
            return Err(range_error("coolDown", 0, 99));
        }
        validate_source_attributes(
            &rule.source_attributes,
            &[
                "level",
                "attack",
                "defence",
                "turnRecovery",
                "instantRecovery",
                "maxHpPercentage",
                "coolDown",
            ],
            "commander rank",
        )?;
    }
    Ok(())
}

pub fn medal_rule_extensions_equal(
    left: &CanonicalMedalRules,
    right: &CanonicalMedalRules,
) -> bool {
    extension_maps(left) == extension_maps(right)
}

pub fn copy_medal_rule_extensions(
    source: &CanonicalMedalRules,
    target: &mut CanonicalMedalRules,
) -> Result<(), CommandError> {
    validate_medal_rules(source)?;
    validate_medal_rules(target)?;
    target.source_attributes = source.source_attributes.clone();
    for (source_medal, target_medal) in source.medals.iter().zip(&mut target.medals) {
        match (source_medal, target_medal) {
            (
                CanonicalMedal::Infantry {
                    levels: source_levels,
                    source_attributes,
                },
                CanonicalMedal::Infantry {
                    levels: target_levels,
                    source_attributes: target_attributes,
                },
            ) => copy_level_extensions(
                source_levels,
                target_levels,
                source_attributes,
                target_attributes,
            ),
            (
                CanonicalMedal::AirForce {
                    levels: source_levels,
                    source_attributes,
                },
                CanonicalMedal::AirForce {
                    levels: target_levels,
                    source_attributes: target_attributes,
                },
            ) => copy_level_extensions(
                source_levels,
                target_levels,
                source_attributes,
                target_attributes,
            ),
            (
                CanonicalMedal::Artillery {
                    levels: source_levels,
                    source_attributes,
                },
                CanonicalMedal::Artillery {
                    levels: target_levels,
                    source_attributes: target_attributes,
                },
            ) => copy_level_extensions(
                source_levels,
                target_levels,
                source_attributes,
                target_attributes,
            ),
            (
                CanonicalMedal::Armour {
                    levels: source_levels,
                    source_attributes,
                },
                CanonicalMedal::Armour {
                    levels: target_levels,
                    source_attributes: target_attributes,
                },
            ) => copy_level_extensions(
                source_levels,
                target_levels,
                source_attributes,
                target_attributes,
            ),
            (
                CanonicalMedal::Navy {
                    levels: source_levels,
                    source_attributes,
                },
                CanonicalMedal::Navy {
                    levels: target_levels,
                    source_attributes: target_attributes,
                },
            ) => copy_level_extensions(
                source_levels,
                target_levels,
                source_attributes,
                target_attributes,
            ),
            (
                CanonicalMedal::Commerce {
                    levels: source_levels,
                    source_attributes,
                },
                CanonicalMedal::Commerce {
                    levels: target_levels,
                    source_attributes: target_attributes,
                },
            ) => copy_level_extensions(
                source_levels,
                target_levels,
                source_attributes,
                target_attributes,
            ),
            _ => return Err(invalid("无法在不同勋章类型之间复制来源扩展属性")),
        }
    }
    for (source_rank, target_rank) in source
        .commander_ranks
        .iter()
        .zip(&mut target.commander_ranks)
    {
        target_rank.source_attributes = source_rank.source_attributes.clone();
    }
    Ok(())
}

trait HasSourceAttributes {
    fn source_attributes(&self) -> &MedalSourceAttributes;
    fn source_attributes_mut(&mut self) -> &mut MedalSourceAttributes;
}

macro_rules! impl_source_attributes {
    ($($ty:ty),+ $(,)?) => {
        $(impl HasSourceAttributes for $ty {
            fn source_attributes(&self) -> &MedalSourceAttributes { &self.source_attributes }
            fn source_attributes_mut(&mut self) -> &mut MedalSourceAttributes { &mut self.source_attributes }
        })+
    };
}

impl_source_attributes!(
    CanonicalInfantryMedalLevel,
    CanonicalAirForceMedalLevel,
    CanonicalArtilleryMedalLevel,
    CanonicalArmourMedalLevel,
    CanonicalNavyMedalLevel,
    CanonicalCommerceMedalLevel,
);

fn copy_level_extensions<T: HasSourceAttributes>(
    source_levels: &[T],
    target_levels: &mut [T],
    source_attributes: &MedalSourceAttributes,
    target_attributes: &mut MedalSourceAttributes,
) {
    *target_attributes = source_attributes.clone();
    for (source, target) in source_levels.iter().zip(target_levels) {
        *target.source_attributes_mut() = source.source_attributes().clone();
    }
}

fn extension_maps(rules: &CanonicalMedalRules) -> Vec<&MedalSourceAttributes> {
    let mut maps = vec![&rules.source_attributes];
    for medal in &rules.medals {
        match medal {
            CanonicalMedal::Infantry {
                levels,
                source_attributes,
            } => {
                maps.push(source_attributes);
                maps.extend(levels.iter().map(HasSourceAttributes::source_attributes));
            }
            CanonicalMedal::AirForce {
                levels,
                source_attributes,
            } => {
                maps.push(source_attributes);
                maps.extend(levels.iter().map(HasSourceAttributes::source_attributes));
            }
            CanonicalMedal::Artillery {
                levels,
                source_attributes,
            } => {
                maps.push(source_attributes);
                maps.extend(levels.iter().map(HasSourceAttributes::source_attributes));
            }
            CanonicalMedal::Armour {
                levels,
                source_attributes,
            } => {
                maps.push(source_attributes);
                maps.extend(levels.iter().map(HasSourceAttributes::source_attributes));
            }
            CanonicalMedal::Navy {
                levels,
                source_attributes,
            } => {
                maps.push(source_attributes);
                maps.extend(levels.iter().map(HasSourceAttributes::source_attributes));
            }
            CanonicalMedal::Commerce {
                levels,
                source_attributes,
            } => {
                maps.push(source_attributes);
                maps.extend(levels.iter().map(HasSourceAttributes::source_attributes));
            }
        }
    }
    maps.extend(
        rules
            .commander_ranks
            .iter()
            .map(|rank| &rank.source_attributes),
    );
    maps
}

fn parse_medal_rules(bytes: &[u8]) -> Result<CanonicalMedalRules, CommandError> {
    std::str::from_utf8(bytes).map_err(|_| invalid("medalrules.xml 必须使用 UTF-8 编码"))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut root_seen = false;
    let mut root_closed = false;
    let mut initial_medals = None;
    let mut root_attributes = MedalSourceAttributes::new();
    let mut active_medal: Option<MedalBuilder> = None;
    let mut commander_open = false;
    let mut medals = Vec::new();
    let mut commander_ranks = Vec::new();
    let mut depth = 0usize;
    let mut events = 0usize;

    loop {
        events += 1;
        if events > MAX_XML_EVENTS {
            return Err(invalid("medalrules.xml XML 事件数量超过安全上限"));
        }
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = element_name(&element)?;
                if depth == 0 {
                    if root_seen || root_closed || name != "medalRules" {
                        return Err(invalid("medalrules.xml 根节点必须是唯一的 medalRules"));
                    }
                    let mut attributes = collect_attributes(&reader, &element)?;
                    initial_medals = Some(take_u32(&mut attributes, "initialMedals", 0, 999_999)?);
                    root_attributes = attributes;
                    root_seen = true;
                } else if depth == 1 && name == "medal" && !commander_open && active_medal.is_none()
                {
                    let attributes = collect_attributes(&reader, &element)?;
                    active_medal = Some(MedalBuilder::new(attributes)?);
                } else if depth == 1
                    && name == "commanderRanks"
                    && active_medal.is_none()
                    && !commander_open
                {
                    let attributes = collect_attributes(&reader, &element)?;
                    if !attributes.is_empty() {
                        return Err(invalid("commanderRanks 不允许扩展属性"));
                    }
                    commander_open = true;
                } else {
                    return Err(invalid(format!(
                        "medalrules.xml 包含不支持的起始节点 {name}"
                    )));
                }
                depth += 1;
            }
            Ok(Event::Empty(element)) => {
                let name = element_name(&element)?;
                if depth == 2 && name == "level" {
                    let attributes = collect_attributes(&reader, &element)?;
                    active_medal
                        .as_mut()
                        .ok_or_else(|| invalid("level 必须位于 medal 节点内"))?
                        .push_level(attributes)?;
                } else if depth == 2 && name == "rank" && commander_open {
                    commander_ranks.push(parse_commander_rank(collect_attributes(
                        &reader, &element,
                    )?)?);
                } else {
                    return Err(invalid(format!("medalrules.xml 包含不支持的空节点 {name}")));
                }
            }
            Ok(Event::End(element)) => {
                if depth == 0 {
                    return Err(invalid("medalrules.xml XML 结束标签不平衡"));
                }
                let name = std::str::from_utf8(element.name().as_ref())
                    .map_err(|_| invalid("medalrules.xml 节点名不是 UTF-8"))?
                    .to_owned();
                depth -= 1;
                if depth == 1 && name == "medal" {
                    let medal = active_medal
                        .take()
                        .ok_or_else(|| invalid("medal 结束标签缺少对应起始节点"))?
                        .finish()?;
                    medals.push(medal);
                } else if depth == 1 && name == "commanderRanks" && commander_open {
                    commander_open = false;
                } else if depth == 0 && name == "medalRules" && root_seen && !root_closed {
                    root_closed = true;
                } else {
                    return Err(invalid(format!(
                        "medalrules.xml 结束节点 {name} 与结构不匹配"
                    )));
                }
            }
            Ok(Event::Text(text)) => {
                let value = text
                    .decode()
                    .map_err(|error| invalid(format!("medalrules.xml 文本无法解码：{error}")))?;
                if !value.trim().is_empty() {
                    return Err(invalid("medalrules.xml 只允许空白文本"));
                }
            }
            Ok(Event::Decl(_)) if !root_seen && depth == 0 => {}
            Ok(Event::DocType(_) | Event::GeneralRef(_)) => {
                return Err(invalid("medalrules.xml 禁止 DTD 和实体引用"));
            }
            Ok(Event::Comment(_) | Event::CData(_) | Event::PI(_)) => {
                return Err(invalid(
                    "medalrules.xml v1 不接受无法无损回写的注释、CDATA 或处理指令",
                ));
            }
            Ok(Event::Eof) => break,
            Ok(_) => return Err(invalid("medalrules.xml 包含不支持的 XML 事件")),
            Err(error) => return Err(invalid(format!("无法解析 medalrules.xml：{error}"))),
        }
    }
    if !root_seen || !root_closed || depth != 0 || active_medal.is_some() || commander_open {
        return Err(invalid("medalrules.xml 缺少完整的 medalRules 结构"));
    }
    let rules = CanonicalMedalRules {
        initial_medals: initial_medals.ok_or_else(|| invalid("缺少 initialMedals"))?,
        medals: order_medals(medals)?,
        commander_ranks: order_commander_ranks(commander_ranks)?,
        source_attributes: root_attributes,
    };
    validate_medal_rules(&rules)?;
    Ok(rules)
}

enum MedalBuilder {
    Infantry(Vec<CanonicalInfantryMedalLevel>, MedalSourceAttributes),
    AirForce(Vec<CanonicalAirForceMedalLevel>, MedalSourceAttributes),
    Artillery(Vec<CanonicalArtilleryMedalLevel>, MedalSourceAttributes),
    Armour(Vec<CanonicalArmourMedalLevel>, MedalSourceAttributes),
    Navy(Vec<CanonicalNavyMedalLevel>, MedalSourceAttributes),
    Commerce(Vec<CanonicalCommerceMedalLevel>, MedalSourceAttributes),
}

impl MedalBuilder {
    fn new(mut attributes: MedalSourceAttributes) -> Result<Self, CommandError> {
        let id = take_required(&mut attributes, "id")?;
        match id.as_str() {
            "infantry" => Ok(Self::Infantry(Vec::new(), attributes)),
            "airForce" => Ok(Self::AirForce(Vec::new(), attributes)),
            "artillery" => Ok(Self::Artillery(Vec::new(), attributes)),
            "armour" => Ok(Self::Armour(Vec::new(), attributes)),
            "navy" => Ok(Self::Navy(Vec::new(), attributes)),
            "commerce" => Ok(Self::Commerce(Vec::new(), attributes)),
            _ => Err(invalid(format!("不支持的 medal id：{id}"))),
        }
    }

    fn push_level(&mut self, mut attributes: MedalSourceAttributes) -> Result<(), CommandError> {
        let level = take_u8(&mut attributes, "value", 1, 3)?;
        match self {
            Self::Infantry(levels, _) => levels.push(CanonicalInfantryMedalLevel {
                level,
                infantry_upgrade: take_u8(&mut attributes, "infantryUpgrade", 0, 5)?,
                infantry_assault: take_bool(&mut attributes, "infantryAssault")?,
                infantry_defence: take_bool(&mut attributes, "infantryDefence")?,
                source_attributes: attributes,
            }),
            Self::AirForce(levels, _) => levels.push(CanonicalAirForceMedalLevel {
                level,
                air_attack_bonus: take_u8(&mut attributes, "airAttackBonus", 0, 20)?,
                air_range_bonus: take_u16(&mut attributes, "airRangeBonus", 0, 2_000)?,
                air_no_cooldown: take_bool(&mut attributes, "airNoCooldown")?,
                source_attributes: attributes,
            }),
            Self::Artillery(levels, _) => levels.push(CanonicalArtilleryMedalLevel {
                level,
                artillery_upgrade: take_u8(&mut attributes, "artilleryUpgrade", 0, 5)?,
                rocket_upgrade: take_u8(&mut attributes, "rocketUpgrade", 0, 5)?,
                artillery_defence: take_bool(&mut attributes, "artilleryDefence")?,
                source_attributes: attributes,
            }),
            Self::Armour(levels, _) => levels.push(CanonicalArmourMedalLevel {
                level,
                armour_upgrade: take_u8(&mut attributes, "armourUpgrade", 0, 5)?,
                tank_upgrade: take_u8(&mut attributes, "tankUpgrade", 0, 5)?,
                heavy_tank_upgrade: take_u8(&mut attributes, "heavyTankUpgrade", 0, 5)?,
                source_attributes: attributes,
            }),
            Self::Navy(levels, _) => levels.push(CanonicalNavyMedalLevel {
                level,
                navy_land_transport: take_bool(&mut attributes, "navyLandTransport")?,
                destroyer_upgrade: take_u8(&mut attributes, "destroyerUpgrade", 0, 5)?,
                cruiser_upgrade: take_u8(&mut attributes, "cruiserUpgrade", 0, 5)?,
                battleship_upgrade: take_u8(&mut attributes, "battleshipUpgrade", 0, 5)?,
                carrier_upgrade: take_u8(&mut attributes, "carrierUpgrade", 0, 5)?,
                source_attributes: attributes,
            }),
            Self::Commerce(levels, _) => levels.push(CanonicalCommerceMedalLevel {
                level,
                money_percent: take_u16(&mut attributes, "moneyPercent", 0, 500)?,
                industry_percent: take_u16(&mut attributes, "industryPercent", 0, 500)?,
                source_attributes: attributes,
            }),
        }
        Ok(())
    }

    fn finish(mut self) -> Result<CanonicalMedal, CommandError> {
        match &mut self {
            Self::Infantry(levels, _) => levels.sort_by_key(|rule| rule.level),
            Self::AirForce(levels, _) => levels.sort_by_key(|rule| rule.level),
            Self::Artillery(levels, _) => levels.sort_by_key(|rule| rule.level),
            Self::Armour(levels, _) => levels.sort_by_key(|rule| rule.level),
            Self::Navy(levels, _) => levels.sort_by_key(|rule| rule.level),
            Self::Commerce(levels, _) => levels.sort_by_key(|rule| rule.level),
        }
        Ok(match self {
            Self::Infantry(levels, source_attributes) => CanonicalMedal::Infantry {
                levels,
                source_attributes,
            },
            Self::AirForce(levels, source_attributes) => CanonicalMedal::AirForce {
                levels,
                source_attributes,
            },
            Self::Artillery(levels, source_attributes) => CanonicalMedal::Artillery {
                levels,
                source_attributes,
            },
            Self::Armour(levels, source_attributes) => CanonicalMedal::Armour {
                levels,
                source_attributes,
            },
            Self::Navy(levels, source_attributes) => CanonicalMedal::Navy {
                levels,
                source_attributes,
            },
            Self::Commerce(levels, source_attributes) => CanonicalMedal::Commerce {
                levels,
                source_attributes,
            },
        })
    }
}

fn parse_commander_rank(
    mut attributes: MedalSourceAttributes,
) -> Result<CanonicalCommanderRankRule, CommandError> {
    Ok(CanonicalCommanderRankRule {
        level: take_u8(&mut attributes, "level", 0, 14)?,
        attack: take_u8(&mut attributes, "attack", 0, 20)?,
        defence: take_u8(&mut attributes, "defence", 0, 20)?,
        turn_recovery: take_u16(&mut attributes, "turnRecovery", 0, 9_999)?,
        instant_recovery: take_u16(&mut attributes, "instantRecovery", 0, 9_999)?,
        max_hp_percentage: take_u16(&mut attributes, "maxHpPercentage", 0, 500)?,
        cool_down: take_u8(&mut attributes, "coolDown", 0, 99)?,
        source_attributes: attributes,
    })
}

fn order_medals(medals: Vec<CanonicalMedal>) -> Result<Vec<CanonicalMedal>, CommandError> {
    let mut ordered: Vec<Option<CanonicalMedal>> = vec![None, None, None, None, None, None];
    for medal in medals {
        let index = match medal {
            CanonicalMedal::Infantry { .. } => 0,
            CanonicalMedal::AirForce { .. } => 1,
            CanonicalMedal::Artillery { .. } => 2,
            CanonicalMedal::Armour { .. } => 3,
            CanonicalMedal::Navy { .. } => 4,
            CanonicalMedal::Commerce { .. } => 5,
        };
        if ordered[index].replace(medal).is_some() {
            return Err(invalid("medalrules.xml 包含重复 medal id"));
        }
    }
    ordered
        .into_iter()
        .map(|medal| medal.ok_or_else(|| invalid("medalrules.xml 缺少固定勋章类型")))
        .collect()
}

fn order_commander_ranks(
    ranks: Vec<CanonicalCommanderRankRule>,
) -> Result<Vec<CanonicalCommanderRankRule>, CommandError> {
    let mut ordered: Vec<Option<CanonicalCommanderRankRule>> = vec![None; COMMANDER_RANK_COUNT];
    for rank in ranks {
        let level = rank.level as usize;
        if ordered[level].replace(rank).is_some() {
            return Err(invalid("medalrules.xml 包含重复 commander rank level"));
        }
    }
    ordered
        .into_iter()
        .map(|rank| rank.ok_or_else(|| invalid("medalrules.xml 缺少 0 到 14 级军衔规则")))
        .collect()
}

fn encode_medal_rules(rules: &CanonicalMedalRules) -> Result<Vec<u8>, CommandError> {
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 4);
    writer
        .write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)))
        .map_err(xml_encode_error)?;
    let root_attributes = attributes_with_extensions(
        [("initialMedals", rules.initial_medals.to_string())],
        &rules.source_attributes,
    );
    write_start(&mut writer, "medalRules", &root_attributes)?;
    for medal in &rules.medals {
        write_medal(&mut writer, medal)?;
    }
    write_start(&mut writer, "commanderRanks", &[])?;
    for rank in &rules.commander_ranks {
        let attributes = attributes_with_extensions(
            [
                ("level", rank.level.to_string()),
                ("attack", rank.attack.to_string()),
                ("defence", rank.defence.to_string()),
                ("turnRecovery", rank.turn_recovery.to_string()),
                ("instantRecovery", rank.instant_recovery.to_string()),
                ("maxHpPercentage", rank.max_hp_percentage.to_string()),
                ("coolDown", rank.cool_down.to_string()),
            ],
            &rank.source_attributes,
        );
        write_empty(&mut writer, "rank", &attributes)?;
    }
    write_end(&mut writer, "commanderRanks")?;
    write_end(&mut writer, "medalRules")?;
    let mut bytes = writer.into_inner().into_inner();
    if !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    Ok(bytes)
}

fn write_medal(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    medal: &CanonicalMedal,
) -> Result<(), CommandError> {
    match medal {
        CanonicalMedal::Infantry {
            levels,
            source_attributes,
        } => {
            write_medal_start(writer, "infantry", source_attributes)?;
            for rule in levels {
                write_level(
                    writer,
                    [
                        ("value", rule.level.to_string()),
                        ("infantryUpgrade", rule.infantry_upgrade.to_string()),
                        ("infantryAssault", bool_value(rule.infantry_assault)),
                        ("infantryDefence", bool_value(rule.infantry_defence)),
                    ],
                    &rule.source_attributes,
                )?;
            }
        }
        CanonicalMedal::AirForce {
            levels,
            source_attributes,
        } => {
            write_medal_start(writer, "airForce", source_attributes)?;
            for rule in levels {
                write_level(
                    writer,
                    [
                        ("value", rule.level.to_string()),
                        ("airAttackBonus", rule.air_attack_bonus.to_string()),
                        ("airRangeBonus", rule.air_range_bonus.to_string()),
                        ("airNoCooldown", bool_value(rule.air_no_cooldown)),
                    ],
                    &rule.source_attributes,
                )?;
            }
        }
        CanonicalMedal::Artillery {
            levels,
            source_attributes,
        } => {
            write_medal_start(writer, "artillery", source_attributes)?;
            for rule in levels {
                write_level(
                    writer,
                    [
                        ("value", rule.level.to_string()),
                        ("artilleryUpgrade", rule.artillery_upgrade.to_string()),
                        ("rocketUpgrade", rule.rocket_upgrade.to_string()),
                        ("artilleryDefence", bool_value(rule.artillery_defence)),
                    ],
                    &rule.source_attributes,
                )?;
            }
        }
        CanonicalMedal::Armour {
            levels,
            source_attributes,
        } => {
            write_medal_start(writer, "armour", source_attributes)?;
            for rule in levels {
                write_level(
                    writer,
                    [
                        ("value", rule.level.to_string()),
                        ("armourUpgrade", rule.armour_upgrade.to_string()),
                        ("tankUpgrade", rule.tank_upgrade.to_string()),
                        ("heavyTankUpgrade", rule.heavy_tank_upgrade.to_string()),
                    ],
                    &rule.source_attributes,
                )?;
            }
        }
        CanonicalMedal::Navy {
            levels,
            source_attributes,
        } => {
            write_medal_start(writer, "navy", source_attributes)?;
            for rule in levels {
                write_level(
                    writer,
                    [
                        ("value", rule.level.to_string()),
                        ("navyLandTransport", bool_value(rule.navy_land_transport)),
                        ("destroyerUpgrade", rule.destroyer_upgrade.to_string()),
                        ("cruiserUpgrade", rule.cruiser_upgrade.to_string()),
                        ("battleshipUpgrade", rule.battleship_upgrade.to_string()),
                        ("carrierUpgrade", rule.carrier_upgrade.to_string()),
                    ],
                    &rule.source_attributes,
                )?;
            }
        }
        CanonicalMedal::Commerce {
            levels,
            source_attributes,
        } => {
            write_medal_start(writer, "commerce", source_attributes)?;
            for rule in levels {
                write_level(
                    writer,
                    [
                        ("value", rule.level.to_string()),
                        ("moneyPercent", rule.money_percent.to_string()),
                        ("industryPercent", rule.industry_percent.to_string()),
                    ],
                    &rule.source_attributes,
                )?;
            }
        }
    }
    write_end(writer, "medal")
}

fn write_medal_start(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    id: &str,
    extensions: &MedalSourceAttributes,
) -> Result<(), CommandError> {
    let attributes = attributes_with_extensions([("id", id.to_owned())], extensions);
    write_start(writer, "medal", &attributes)
}

fn write_level<const N: usize>(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    known: [(&str, String); N],
    extensions: &MedalSourceAttributes,
) -> Result<(), CommandError> {
    let attributes = attributes_with_extensions(known, extensions);
    write_empty(writer, "level", &attributes)
}

fn attributes_with_extensions<const N: usize>(
    known: [(&str, String); N],
    extensions: &MedalSourceAttributes,
) -> Vec<(String, String)> {
    known
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .chain(
            extensions
                .iter()
                .map(|(name, value)| (name.clone(), value.clone())),
        )
        .collect()
}

fn write_start(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), CommandError> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Start(element))
        .map_err(xml_encode_error)
}

fn write_empty(
    writer: &mut Writer<Cursor<Vec<u8>>>,
    name: &str,
    attributes: &[(String, String)],
) -> Result<(), CommandError> {
    let mut element = BytesStart::new(name);
    for (key, value) in attributes {
        element.push_attribute((key.as_str(), value.as_str()));
    }
    writer
        .write_event(Event::Empty(element))
        .map_err(xml_encode_error)
}

fn write_end(writer: &mut Writer<Cursor<Vec<u8>>>, name: &str) -> Result<(), CommandError> {
    writer
        .write_event(Event::End(BytesEnd::new(name)))
        .map_err(xml_encode_error)
}

fn collect_attributes(
    reader: &Reader<&[u8]>,
    element: &BytesStart<'_>,
) -> Result<MedalSourceAttributes, CommandError> {
    let mut values = MedalSourceAttributes::new();
    for attribute in element.attributes().with_checks(true) {
        let attribute =
            attribute.map_err(|error| invalid(format!("medalrules.xml 属性无效：{error}")))?;
        let name = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| invalid("medalrules.xml 属性名不是 UTF-8"))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Explicit1_0, reader.decoder())
            .map_err(|error| invalid(format!("medalrules.xml 属性 {name} 无法解码：{error}")))?
            .into_owned();
        if values.insert(name.clone(), value).is_some() {
            return Err(invalid(format!("medalrules.xml 包含重复属性 {name}")));
        }
    }
    Ok(values)
}

fn element_name(element: &BytesStart<'_>) -> Result<String, CommandError> {
    std::str::from_utf8(element.name().as_ref())
        .map(str::to_owned)
        .map_err(|_| invalid("medalrules.xml 节点名不是 UTF-8"))
}

fn take_required(
    attributes: &mut MedalSourceAttributes,
    name: &str,
) -> Result<String, CommandError> {
    attributes
        .remove(name)
        .ok_or_else(|| invalid(format!("medalrules.xml 缺少必需属性 {name}")))
}

fn take_u8(
    attributes: &mut MedalSourceAttributes,
    name: &str,
    minimum: u8,
    maximum: u8,
) -> Result<u8, CommandError> {
    let value = take_u32(attributes, name, minimum.into(), maximum.into())?;
    u8::try_from(value).map_err(|_| range_error(name, minimum, maximum))
}

fn take_u16(
    attributes: &mut MedalSourceAttributes,
    name: &str,
    minimum: u16,
    maximum: u16,
) -> Result<u16, CommandError> {
    let value = take_u32(attributes, name, minimum.into(), maximum.into())?;
    u16::try_from(value).map_err(|_| range_error(name, minimum, maximum))
}

fn take_u32(
    attributes: &mut MedalSourceAttributes,
    name: &str,
    minimum: u32,
    maximum: u32,
) -> Result<u32, CommandError> {
    let raw = take_required(attributes, name)?;
    let value = raw
        .parse::<u32>()
        .map_err(|_| field_error(name, format!("{name} 必须是十进制非负整数")))?;
    if !(minimum..=maximum).contains(&value) {
        return Err(range_error(name, minimum, maximum));
    }
    Ok(value)
}

fn take_bool(attributes: &mut MedalSourceAttributes, name: &str) -> Result<bool, CommandError> {
    match take_required(attributes, name)?.as_str() {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(field_error(name, format!("{name} 只能是 0 或 1"))),
    }
}

fn validate_levels<T>(
    levels: &[T],
    level: impl Fn(&T) -> u8,
    label: &str,
) -> Result<(), CommandError> {
    if levels.len() != MEDAL_LEVEL_COUNT
        || levels
            .iter()
            .enumerate()
            .any(|(index, rule)| level(rule) as usize != index + 1)
    {
        return Err(field_error(
            "medals",
            format!("{label} 必须精确包含按 1、2、3 排列的三级规则"),
        ));
    }
    Ok(())
}

fn validate_source_attributes(
    attributes: &MedalSourceAttributes,
    reserved: &[&str],
    label: &str,
) -> Result<(), CommandError> {
    let reserved = reserved.iter().copied().collect::<BTreeSet<_>>();
    for (name, value) in attributes {
        if name.is_empty()
            || name.len() > 128
            || reserved.contains(name.as_str())
            || name.chars().any(char::is_whitespace)
        {
            return Err(field_error(
                "sourceAttributes",
                format!("{label} 包含无效或冲突的来源属性 {name}"),
            ));
        }
        if value.len() > 4_096 || value.chars().any(|character| character.is_control()) {
            return Err(field_error(
                "sourceAttributes",
                format!("{label} 的来源属性 {name} 包含无效值"),
            ));
        }
    }
    Ok(())
}

fn project_for_bytes(rules: CanonicalMedalRules, bytes: &[u8]) -> CanonicalMedalRulesProject {
    CanonicalMedalRulesProject {
        initialized: true,
        file: Some(CanonicalMedalRulesFile {
            path: MEDAL_RULES_FILE.into(),
            byte_length: bytes.len() as u64,
            sha256: sha256(bytes),
        }),
        rules,
    }
}

fn bool_value(value: bool) -> String {
    if value { "1" } else { "0" }.into()
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn range_error(
    field: impl Into<String>,
    minimum: impl std::fmt::Display,
    maximum: impl std::fmt::Display,
) -> CommandError {
    let field = field.into();
    field_error(
        &field,
        format!("{field} 必须在 {minimum} 到 {maximum} 之间"),
    )
}

fn field_error(field: impl Into<String>, message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MEDAL_RULES", message, false).field(field)
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_MEDAL_RULES", message, false)
}

fn xml_encode_error(error: std::io::Error) -> CommandError {
    invalid(format!("无法编码 medalrules.xml：{error}"))
}

