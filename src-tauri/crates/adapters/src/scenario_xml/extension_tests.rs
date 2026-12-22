use super::*;

#[test]
fn fuxing_hp_mode_survives_save_reopen_and_reference_inspection() {
    let source = br#"<battle map="1"><list name="country"><country id="FRA" name="FRA"/></list><list name="area"><area id="0" country="FRA"><army type="caravel" hp="180" editorHpMode="absolute-v1" morale="9"/></area></list></battle>"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("conquest_1.xml");
    fs::write(&path, source).unwrap();
    let before = inspect_scenario_xml(&path).unwrap();
    let mut area = before.scenario.areas[&0].clone();
    area.armies[0].level = 2;
    let edited = encode_scenario_area_state(directory.path(), &before.contract, &area).unwrap();
    let after = parse_scenario_xml(&edited.bytes, "conquest_1.xml").unwrap();
    assert_eq!(after.areas[&0].armies[0].source_attributes["editorHpMode"], "absolute-v1");
    assert_eq!(after.areas[&0].armies[0].hp, Some(180));
    assert!(!scenario_source_extensions_present(&edited.bytes).unwrap());
    let unsupported = std::str::from_utf8(source).unwrap().replace("absolute-v1", "other-area:7");
    assert!(scenario_source_extensions_present(unsupported.as_bytes()).unwrap());
    let unmarked = std::str::from_utf8(source).unwrap().replace(" editorHpMode=\"absolute-v1\"", "");
    let original = parse_scenario_xml(unmarked.as_bytes(), "conquest_1.xml").unwrap();
    assert!(!original.areas[&0].armies[0].source_attributes.contains_key("editorHpMode"));
    assert_eq!(fs::read(&path).unwrap(), source);
}

#[test]
fn fuxing_morale_survives_unrelated_edits_reopen_and_batch_save() {
    let source = br#"<battle map="1"><list name="country"><country id="FRA" name="FRA"/></list><list name="area"><area id="0" country="FRA"><army type="caravel" hp="180" morale="9" moraleupturn="2" loading="1" designation="15"/></area></list></battle>"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("conquest_1.xml");
    fs::write(&path, source).unwrap();
    let before = inspect_scenario_xml(&path).unwrap();
    let mut area = before.scenario.areas[&0].clone();
    assert_eq!(area.armies[0].morale, Some(9));
    area.armies[0].hp = Some(170);
    let edited = encode_scenario_area_state(directory.path(), &before.contract, &area).unwrap();
    assert_eq!(fs::read(&path).unwrap(), source);
    fs::write(&path, edited.bytes).unwrap();
    let reopened = inspect_scenario_xml(&path).unwrap();
    let army = &reopened.scenario.areas[&0].armies[0];
    assert_eq!((army.hp, army.morale, army.morale_up_turn), (Some(170), Some(9), Some(2)));
    assert_eq!(army.source_attributes["loading"], "1");
    assert_eq!(army.source_attributes["designation"], "15");
    
    
    assert!(validate_scenario_army_morale(Some(9), None).is_err());
    for value in 0..=12 {
        validate_scenario_army_morale(Some(value), Some("fuxing-v1")).unwrap();
    }
    assert!(validate_scenario_army_morale(Some(13), Some("fuxing-v1")).is_err());
    for value in [None, Some(0), Some(1), Some(2)] {
        validate_scenario_army_morale(value, None).unwrap();
    }
    let mut normalized = reopened.scenario.areas[&0].clone();
    normalized.armies[0].morale = Some(12);
    normalize_scenario_area_for_xml(&mut normalized);
    let replacement = BTreeMap::from([(0, Some(normalized.clone()))]);
    let edited = encode_scenario_areas_state(directory.path(), &reopened.contract, &replacement).unwrap();
    let after = parse_scenario_xml(&edited.bytes, "conquest_1.xml").unwrap();
    assert_eq!(after.areas[&0], normalized);
    assert_eq!(reopened.scenario.areas[&0].armies[0].morale, Some(9));
}

#[test]
fn fuxing_tutorial_reference_inspection_preserves_scalars_and_unknown_guards() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tutorails.xml");
    let source = br#"<battle map="1"><list name="country"><country id="FRA" name="FRA" oil="125"/></list><list name="area"><area id="7" country="FRA" commoditytype="3" fun="0" taxrate="10" people="200"><army type="farmer" designation="2" organization="8"/></area></list></battle>"#;
    fs::write(&path, source).unwrap();
    assert!(inspect_legacy_map_scenario_xml(&path).is_err());
    fs::write(directory.path().join("armydef.xml"), br#"<armies runtimeProfile="fuxing-v1"><country name="others"><army type="infantry" strength="100" movement="2" minatk="4" maxatk="6"/></country></armies>"#).unwrap();
    let inspected = inspect_legacy_map_scenario_xml(&path).unwrap();
    assert_eq!(inspected.map_id, 1);
    assert!(inspected.referenced_area_ids.contains(&7));
    assert_eq!(fs::read(&path).unwrap(), source);
    assert!(scenario_source_extensions_present(source).unwrap());
    for (from, to) in [("oil=\"125\"", "oil=\"other-map:2\""),
        ("people=\"200\"", "people=\"200\" customMap=\"2\""),
        ("organization=\"8\"", "organization=\"2147483648\"")] {
        let unsupported = std::str::from_utf8(source).unwrap().replace(from, to);
        fs::write(&path, &unsupported).unwrap();
        assert!(inspect_legacy_map_scenario_xml(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), unsupported);
    }
}

#[test]
fn legacy_world_wrap_preserves_precedence_and_inheritance() {
    for (attributes, enabled, inherited) in [
        ("", false, true),
        (r#"wrap="1""#, true, false),
        (r#"wrap="0""#, false, false),
        (r#"wrap="2""#, false, false),
        (r#"wrap="-1""#, false, false),
        (r#"worldWrap="2""#, true, false),
        (r#"worldWrap="0" wrap="1""#, false, false),
        (r#"worldWrap="1" wrap="0""#, true, false),
    ] {
        let source = format!(r#"<battle map="1" {attributes}><list name="country"/><list name="area"/></battle>"#);
        let scenario = parse_scenario_xml(source.as_bytes(), "conquest_1.xml").unwrap();
        assert_eq!(scenario.world_wrap, enabled, "{attributes}");
        assert_eq!(scenario.rule_inheritance.world_wrap, inherited, "{attributes}");
        assert!(!scenario_source_extensions_present(source.as_bytes()).unwrap());
    }
}

#[test]
fn legacy_world_wrap_roundtrip_keeps_mod_content_and_old_runtime_in_sync() {
    let source = br#"<battle map="1" wrap="1" currentturn="9"><list name="country"/><list name="area"/><list name="mod"><trade value="3"/></list></battle>"#;
    for enabled in [false, true] {
        let encoded = rewrite_scenario_world_wrap(source, enabled, false).unwrap();
        let scenario = parse_scenario_xml(&encoded, "conquest_1.xml").unwrap();
        assert_eq!(scenario.world_wrap, enabled);
        assert!(!scenario.rule_inheritance.world_wrap);
        let xml = std::str::from_utf8(&encoded).unwrap();
        let value = if enabled { "1" } else { "0" };
        assert!(xml.contains(&format!("worldWrap=\"{value}\"")));
        assert!(xml.contains(&format!(" wrap=\"{value}\"")));
        assert!(xml.contains("currentturn=\"9\""));
        assert!(xml.contains("<trade value=\"3\"/>"));
        let inherited = rewrite_scenario_world_wrap(&encoded, false, true).unwrap();
        let reopened = parse_scenario_xml(&inherited, "conquest_1.xml").unwrap();
        assert!(!reopened.world_wrap);
        assert!(reopened.rule_inheritance.world_wrap);
        assert!(!std::str::from_utf8(&inherited).unwrap().contains("Wrap="));
        assert!(!std::str::from_utf8(&inherited).unwrap().contains("wrap="));
    }
    let modern = br#"<battle map="1"><list name="country"/><list name="area"/></battle>"#;
    let encoded = rewrite_scenario_world_wrap(modern, true, false).unwrap();
    assert!(!std::str::from_utf8(&encoded).unwrap().contains(" wrap="));
}

#[test]
fn country_profile_batch_keeps_mod_xml_and_scenario_overrides() {
    let source = br#"<battle map="1" customScenario="keep"><list name="country"><country id="FRA" name="FRA" alliance="201" a="200" money="-20" industry="5" oil="125" customModRule="keep"/><country id="SPA" name="SPA" alliance="202" a="180" money="12"/></list><list name="area"><area id="1" country="FRA"/><area id="2" country="SPA"/></list><list name="mod"><trade enabled="1"/></list></battle>"#;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("conquest_1.xml");
    fs::write(&path, source).unwrap();
    let original = inspect_scenario_xml(&path).unwrap();
    let mut profile = original.scenario.countries[0].clone();
    profile.alpha = "199".into();
    profile.money = "700".into();
    let project = domain::CanonicalCountryProfileProject {
        initialized: true, version: 1,
        profiles: vec![domain::CanonicalCountryProfile { display_name: "France".into(), country: profile }],
        scenario_overrides: vec![domain::CanonicalCountryScenarioOverride {
            scenario_file_name: "CONQUEST_1.XML".into(), country_id: "FRA".into(),
            fields: vec![domain::CountryProfileField::Money],
        }],
    };
    let countries: Vec<_> = original.scenario.countries.iter().map(|country|
        project.effective_country("conquest_1.xml", country)).collect();
    let encoded = encode_scenario_countries_state(directory.path(), &original.contract, &countries).unwrap();
    let reopened = parse_scenario_xml(&encoded.bytes, "conquest_1.xml").unwrap();
    assert_eq!(reopened.countries[0].alpha, "199");
    assert_eq!(reopened.countries[0].money, "-20");
    assert_eq!(reopened.countries[1], original.scenario.countries[1]);
    assert_eq!(reopened.areas, original.scenario.areas);
    let xml = std::str::from_utf8(&encoded.bytes).unwrap();
    for fragment in ["oil=\"125\"", "customModRule=\"keep\"", "customScenario=\"keep\"", "<trade enabled=\"1\"/>"] {
        assert!(xml.contains(fragment), "{fragment}");
    }
    assert_eq!(fs::read(&path).unwrap(), source);
    let mut reordered = countries.clone();
    reordered.reverse();
    assert!(encode_scenario_countries_state(directory.path(), &original.contract, &reordered).is_err());
    fs::write(&path, source.iter().copied().chain(b"<!-- external change -->".iter().copied()).collect::<Vec<_>>()).unwrap();
    assert!(encode_scenario_countries_state(directory.path(), &original.contract, &countries).is_err());
}

#[test]
fn legacy_ten_level_constructions_keep_source_values() {
    for kind in ["city", "industry"] {
        for level in 1..=10 {
            let source = format!(r#"<battle map="1"><list name="country"/><list name="area"><area id="1" construction="{kind}" level="{level}"/></list><list name="dialogue"/></battle>"#);
            let scenario = parse_scenario_xml(source.as_bytes(), "battle_nato4.xml").unwrap();
            let area = &scenario.areas[&1];
            assert_eq!(area.construction.level, level);
            validate_scenario_area(area).unwrap();
        }
    }
    let mut rules = domain::GameplayRules::default();
    for id in ["city", "industry"] {
        rules.construction_rules.push(domain::ConstructionRule {
            id: id.into(),
            levels: vec![domain::ConstructionLevel::default(); 10],
        });
    }
    let bytes = crate::encode_gameplay_rules(&rules).unwrap();
    assert_eq!(crate::decode_gameplay_rules(&bytes).unwrap(), rules);
    rules.construction_rules[0].levels.push(domain::ConstructionLevel::default());
    assert!(crate::encode_gameplay_rules(&rules).is_err());
}

#[test]
fn legacy_country_defeat_and_debt_survive_editing() {
    let source = br#"<battle map="1"><list name="country"><country id="gb" name="gb" commander="Montgomery" ai="0" defeated="capitallost" money="-5000" industry="-12" taxfactor="1" techlevel="1" alliance="b" r="255" g="185" b="15" a="90" customModRule="keep"/></list><list name="area"/><list name="dialogue"/></battle>"#;
    let scenario = parse_scenario_xml(source, "battle_nato4.xml").unwrap();
    let mut country = scenario.countries[0].clone();
    for rule in ["land", "army", "core", "capitallost", "legacycore"] {
        country.defeated = rule.into();
        validate_scenario_country(&country).unwrap();
        let bytes = rewrite_scenario_country(source, ScenarioCountryMutation::Put {
            original_id: Some("gb"),
            replacement: &country,
        }).unwrap();
        let reopened = parse_scenario_xml(&bytes, "battle_nato4.xml").unwrap();
        assert_eq!(reopened.countries[0], country);
        assert!(String::from_utf8(bytes).unwrap().contains("customModRule=\"keep\""));
    }
    for value in ["-2147483648", "2147483647"] {
        country.money = value.into();
        country.industry = value.into();
        validate_scenario_country(&country).unwrap();
    }
    for value in ["-2147483649", "2147483648", "1.5", "", " -1"] {
        country.money = value.into();
        assert!(validate_scenario_country(&country).is_err());
    }
    country.money = "0".into();
    country.defeated = "unknown".into();
    assert!(validate_scenario_country(&country).is_err());
}

#[test]
fn modeled_country_control_is_not_an_unknown_map_reference() {
    let source = br#"<battle map="3"><list name="country"><country id="am" controlMode="fixed"/></list><list name="area"/><list name="dialogue"/></battle>"#;
    assert!(!scenario_source_extensions_present(source).unwrap());
    let unknown = String::from_utf8(source.to_vec()).unwrap().replace("controlMode", "customAreaReference");
    assert!(scenario_source_extensions_present(unknown.as_bytes()).unwrap());
}

#[test]
fn numeric_mod_alliances_and_defeat_rules_survive_country_edits() {
    let source = br#"<battle map="1"><list name="country"><country id="FRA" name="FRA" commander="common3" ai="1" defeated="all" money="-20" industry="0" taxfactor="1" techlevel="1" alliance="201" r="255" g="185" b="15" a="90" oil="125" customModRule="keep"/></list><list name="area"/><list name="dialogue"/></battle>"#;
    let mut country = parse_scenario_xml(source, "conquest_1.xml").unwrap().countries.remove(0);
    country.money = "123".into();
    for alliance in ["8", "93", "201", "319", "2147483647"] {
        for rule in ["all", "area", "total", "none", "never"] {
            country.alliance = alliance.into();
            country.defeated = rule.into();
            let bytes = rewrite_scenario_country(source, ScenarioCountryMutation::Put {
                original_id: Some("FRA"), replacement: &country,
            }).unwrap();
            assert_eq!(parse_scenario_xml(&bytes, "conquest_1.xml").unwrap().countries[0], country);
            let xml = String::from_utf8(bytes).unwrap();
            assert!(xml.contains("oil=\"125\""));
            assert!(xml.contains("customModRule=\"keep\""));
        }
    }
    for alliance in ["-1", "+2", "01", "1.0", "2147483648", "201 ", "", "unknown"] {
        country.alliance = alliance.into();
        assert!(validate_scenario_country(&country).is_err(), "{alliance}");
    }
}

#[test]
fn numeric_mod_diplomacy_retains_distinct_factions() {
    let source = br#"<battle map="1"><list name="country"/><list name="area"/><list name="diplomacy" enabled="1"><relation from="201" to="202" state="war"/><relation from="8" to="319" state="alliance"/></list></battle>"#;
    let scenario = parse_scenario_xml(source, "conquest_1.xml").unwrap();
    let rules = scenario.diplomacy.unwrap();
    assert_eq!(rules.relations.len(), 2);
    assert_eq!(rules.relations[0].from, "201");
    assert_eq!(rules.relations[0].to, "202");
    assert_eq!(rules.relations[1].from, "319");
    assert_eq!(rules.relations[1].to, "h");
    assert!(parse_diplomacy_alliance("93").is_err());
    assert!(parse_diplomacy_alliance("2147483648").is_err());
    assert_eq!(parse_diplomacy_alliance("16844287").unwrap(), "x0105ff");
}
