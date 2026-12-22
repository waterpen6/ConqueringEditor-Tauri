use super::*;

pub(super) fn validate_combat_rules(rules: &domain::ArmyCombatRules) -> Result<(), CommandError> {
    if rules.land_attack_navy_received_bonus_percent > 1_000 || rules.navy_against_land_bonus_percent > 1_000 {
        return Err(invalid("全局海陆伤害加成须为 0 到 1000 的整数百分比"));
    }
    Ok(())
}

pub(super) fn rewrite_combat_rules(bytes: &[u8], rules: &domain::ArmyCombatRules) -> Result<Vec<u8>, CommandError> {
    validate_combat_rules(rules)?;
    let prefix = usize::from(bytes.starts_with(&[0xef, 0xbb, 0xbf])) * 3;
    let mut reader = Reader::from_reader(&bytes[prefix..]);
    loop {
        let start = prefix + reader.buffer_position() as usize;
        match reader.read_event().map_err(|error| invalid(error.to_string()))? {
            Event::Start(element) if element.name().as_ref() == b"armies" => {
                let end = prefix + reader.buffer_position() as usize;
                let mut root = BytesStart::new("armies");
                for attribute in element.attributes() {
                    let attribute = attribute.map_err(|error| invalid(error.to_string()))?;
                    if !matches!(attribute.key.as_ref(), b"landattacknavyreceivedbonus" | b"navyagainstlandbonus") {
                        root.push_attribute(attribute);
                    }
                }
                let counter = rules.land_attack_navy_received_bonus_percent.to_string();
                let navy = rules.navy_against_land_bonus_percent.to_string();
                root.push_attribute(("landattacknavyreceivedbonus", counter.as_str()));
                root.push_attribute(("navyagainstlandbonus", navy.as_str()));
                let mut writer = Writer::new(Vec::new());
                writer.write_event(Event::Start(root)).map_err(|error| invalid(error.to_string()))?;
                let mut output = bytes.to_vec();
                output.splice(start..end, writer.into_inner());
                return Ok(output);
            }
            Event::Eof => return Err(invalid("兵种定义缺少 armies 根节点")),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_rules_preserve_country_and_matchup_bytes() {
        let source = b"<armies custom='kept'><country name='others'><army type='infantry' strength='10' movement='2' minatk='1' maxatk='3'><matchup target='destroyer' attackbonus='25' damagereduction='10'/></army></country></armies>";
        let rules = domain::ArmyCombatRules { land_attack_navy_received_bonus_percent: 100, navy_against_land_bonus_percent: 25 };
        let result = rewrite_combat_rules(source, &rules).unwrap();
        let source_body = &source[source.iter().position(|byte| *byte == b'>').unwrap() + 1..];
        let result_body = &result[result.iter().position(|byte| *byte == b'>').unwrap() + 1..];
        assert_eq!(source_body, result_body);
        let parsed = parse_document(&result).unwrap();
        assert_eq!(parsed.catalog.combat_rules, rules);
        assert_eq!(rewrite_combat_rules(&result, &rules).unwrap(), result);
        let invalid = domain::ArmyCombatRules { navy_against_land_bonus_percent: 1001, ..rules };
        assert!(rewrite_combat_rules(source, &invalid).is_err());
    }
}
