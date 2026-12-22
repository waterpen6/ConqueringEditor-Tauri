use super::*;

#[derive(Debug, Clone)]
pub(super) enum MapSemanticEditTarget {
    Area {
        area_id: u32,
        before: Box<CanonicalArea>,
        after: Box<CanonicalArea>,
    },
    AreaBatch {
        before: BTreeMap<u32, CanonicalArea>,
        after: BTreeMap<u32, CanonicalArea>,
    },
    Passage {
        edge: CanonicalBlockedEdge,
        before: domain::CanonicalPassageState,
        after: domain::CanonicalPassageState,
    },
    BlockedEdge {
        edge: CanonicalBlockedEdge,
        before_blocked: bool,
        after_blocked: bool,
    },
    PhysicalEdge {
        edge: CanonicalBlockedEdge,
        before_direction: Option<domain::CanonicalDirectedEdge>,
        after_direction: Option<domain::CanonicalDirectedEdge>,
        before_connected: bool,
        after_connected: bool,
        before_blocked: bool,
        after_blocked: bool,
    },
    RasterCells {
        changes: Box<[RasterCellChange]>,
        before_areas: BTreeMap<u32, CanonicalArea>,
        after_areas: BTreeMap<u32, CanonicalArea>,
    },
    Resize {
        before: Box<CanonicalMap>,
        after: Box<CanonicalMap>,
    },
    WrapX {
        before: bool,
        after: bool,
    },
    Presentation {
        before: Box<CanonicalMapPresentation>,
        after: Box<CanonicalMapPresentation>,
    },
    Annotations {
        before: Vec<CanonicalAnnotation>,
        after: Vec<CanonicalAnnotation>,
        before_assets: Vec<CanonicalAnnotationAsset>,
        after_assets: Vec<CanonicalAnnotationAsset>,
    },
    PresentationAsset {
        target: MapPresentationAssetTarget,
        relative_path: String,
        before_sha256: String,
        after_sha256: String,
    },
}

impl MapSemanticEditTarget {
    pub(super) fn topology_edge(&self) -> Option<CanonicalBlockedEdge> {
        match self {
            Self::Passage { edge, .. } | Self::BlockedEdge { edge, .. } | Self::PhysicalEdge { edge, .. } => Some(*edge),
            Self::Area { .. }
            | Self::AreaBatch { .. }
            | Self::RasterCells { .. }
            | Self::Resize { .. }
            | Self::WrapX { .. }
            | Self::Presentation { .. }
            | Self::Annotations { .. }
            | Self::PresentationAsset { .. } => None,
        }
    }
}

pub(super) struct TopologyEditSource<'a> {
    pub(super) map: &'a CanonicalMap,
    pub(super) edge: CanonicalBlockedEdge,
    pub(super) connected: bool,
}

impl SemanticEdit {
    pub(super) fn affected_entities(&self) -> Vec<String> {
        match &self.target {
            SemanticEditTarget::Map { map_id, edit, .. } => match edit {
                MapSemanticEditTarget::Area { area_id, before, after } => {
                    let mut entities = vec![format!("map:{map_id}:area:{area_id}")];
                    
                    if before.bounds != after.bounds {
                        entities.push(format!("map:{map_id}:area-geometry:{area_id}"));
                    }
                    entities
                }
                MapSemanticEditTarget::AreaBatch { before, after } => after
                    .iter()
                    .map(|(area_id, area)| {
                        if before.get(area_id).is_some_and(|previous| previous.terrain != area.terrain) {
                            format!("map:{map_id}:area:{area_id}")
                        } else {
                            format!("map:{map_id}:area:{area_id}:economy")
                        }
                    })
                    .collect(),
                MapSemanticEditTarget::Passage { edge, .. } | MapSemanticEditTarget::BlockedEdge { edge, .. } => {
                    vec![format!("map:{map_id}:edge:{}:{}", edge.left, edge.right)]
                }
                MapSemanticEditTarget::PhysicalEdge { edge, .. } => vec![format!(
                    "map:{map_id}:physical-edge:{}:{}",
                    edge.left, edge.right
                )],
                MapSemanticEditTarget::RasterCells { after_areas, .. } => {
                    let mut entities = vec![format!("map:{map_id}:raster")];
                    entities.extend(
                        after_areas
                            .keys()
                            .map(|area_id| format!("map:{map_id}:area:{area_id}")),
                    );
                    entities
                }
                MapSemanticEditTarget::Resize { .. } => {
                    vec![format!("map:{map_id}:dimensions")]
                }
                MapSemanticEditTarget::WrapX { .. } => {
                    vec![format!("map:{map_id}:wrap-x")]
                }
                MapSemanticEditTarget::Presentation { .. } => {
                    vec![format!("map:{map_id}:presentation")]
                }
                MapSemanticEditTarget::Annotations { .. } => {
                    vec![format!("map:{map_id}:annotations")]
                }
                MapSemanticEditTarget::PresentationAsset { relative_path, .. } => {
                    vec![format!("map:{map_id}:presentation:asset:{relative_path}")]
                }
            },
            SemanticEditTarget::ScenarioLifecycle {
                identity,
                related_conquest_list,
                related_battle_presentation,
                related_battle_entry_atlases,
                related_campaign_card_atlases,
                related_string_tables,
                related_events,
                ..
            } => {
                let mut entities = vec![format!("scenario:{}:lifecycle", identity.scenario_id)];
                if related_conquest_list.is_some() {
                    entities.push(format!(
                        "{CONQUEST_LIST_IMPORT_ID}:{}",
                        adapters::CONQUEST_LIST_FILE
                    ));
                }
                if related_battle_presentation.is_some() {
                    entities.push(format!(
                        "{BATTLE_PRESENTATION_IMPORT_ID}:{}",
                        adapters::BATTLE_PRESENTATION_FILE
                    ));
                }
                if let Some(related) = related_battle_entry_atlases {
                    entities.extend(changed_managed_file_entities(
                        BATTLE_ENTRY_ATLASES_IMPORT_ID,
                        &related.before.inspection.files,
                        &related.after.inspection.files,
                    ));
                }
                if let Some(related) = related_campaign_card_atlases {
                    entities.extend(changed_managed_file_entities(
                        CAMPAIGN_CARD_ATLASES_IMPORT_ID,
                        &related.before.inspection.files,
                        &related.after.inspection.files,
                    ));
                }
                if related_string_tables.is_some() {
                    entities.push(format!(
                        "{STRING_TABLES_IMPORT_ID}:conquest name {}",
                        identity
                            .scenario_id
                            .strip_prefix("conquest_")
                            .unwrap_or(identity.scenario_id.as_str())
                    ));
                }
                if let Some(related) = related_events {
                    entities.push(format!(
                        "scenario-events:{}",
                        related.after.document.file_name
                    ));
                }
                entities
            }
            SemanticEditTarget::ScenarioArea {
                scenario_id, after, related_gameplay, ..
            } => {
                let mut entities = vec![format!("scenario:{scenario_id}:area:{}:objects", after.id)];
                if related_gameplay.is_some() { entities.push(GAMEPLAY_RULES_IMPORT_ID.into()); }
                entities
            }
            SemanticEditTarget::ScenarioAreaEnable {
                scenario_id,
                area_id,
                after,
                ..
            } => vec![
                format!("scenario:{scenario_id}:area:{area_id}:enabled"),
                format!("scenario:{scenario_id}:runtime:{}", after.file_name),
            ],
            SemanticEditTarget::ScenarioAreaBrush {
                scenario_id,
                area_ids,
                after_area_enable,
                ..
            } => {
                let mut entities = area_ids
                    .iter()
                    .flat_map(|area_id| {
                        [
                            format!("scenario:{scenario_id}:area:{area_id}:country"),
                            format!("scenario:{scenario_id}:area:{area_id}:enabled"),
                        ]
                    })
                    .collect::<Vec<_>>();
                entities.push(format!(
                    "scenario:{scenario_id}:runtime:{}",
                    after_area_enable.file_name
                ));
                entities
            }
            SemanticEditTarget::ScenarioAreaBatch {
                related_gameplay,
                scenario_id,
                area_ids,
                after_area_enable,
                ..
            } => {
                let mut entities = area_ids
                    .iter()
                    .map(|area_id| format!("scenario:{scenario_id}:area:{area_id}:batch"))
                    .collect::<Vec<_>>();
                if related_gameplay.is_some() { entities.push(GAMEPLAY_RULES_IMPORT_ID.into()); }
                entities.push(format!(
                    "scenario:{scenario_id}:runtime:{}",
                    after_area_enable.file_name
                ));
                entities
            }
            SemanticEditTarget::ScenarioDialogues { scenario_id, .. } => {
                vec![format!("scenario:{scenario_id}:dialogues")]
            }
            SemanticEditTarget::ScenarioDiplomacy { scenario_id, .. } => {
                vec![format!("scenario:{scenario_id}:diplomacy")]
            }
            SemanticEditTarget::ScenarioMaintenance { scenario_id, .. } => {
                vec![format!("scenario:{scenario_id}:maintenance")]
            }
            SemanticEditTarget::ScenarioTax { scenario_id, .. } => {
                vec![format!("scenario:{scenario_id}:tax")]
            }
            SemanticEditTarget::ScenarioWorldWrap { scenario_id, .. } => {
                vec![format!("scenario:{scenario_id}:world-wrap")]
            }
            SemanticEditTarget::ScenarioCountries {
                scenario_id,
                affected_country_ids,
                related_event,
                related_definitions,
                related_visuals,
                related_profiles,
                ..
            } => {
                let mut entities = vec![format!("scenario:{scenario_id}:countries")];
                entities.extend(
                    affected_country_ids
                        .iter()
                        .map(|id| format!("scenario:{scenario_id}:country:{id}")),
                );
                if let Some(related_event) = related_event {
                    entities.push(format!("scenario-events:{}", related_event.after.file_name));
                }
                if related_definitions.is_some() {
                    entities.push("project-country-definitions:armydef.xml".into());
                    entities.push("project-country-definitions:carddef.xml".into());
                }
                if let Some(related_visuals) = related_visuals {
                    entities.extend(
                        related_visuals
                            .after_contract
                            .files
                            .keys()
                            .filter(|file_name| {
                                related_visuals.before_contract.files.get(*file_name)
                                    != related_visuals.after_contract.files.get(*file_name)
                            })
                            .map(|file_name| format!("project-country-visuals:{file_name}")),
                    );
                }
                if related_profiles.is_some() {
                    entities.push(format!("{COUNTRY_PROFILES_IMPORT_ID}:{}", adapters::COUNTRY_PROFILES_FILE));
                }
                entities
            }
            SemanticEditTarget::ArmyDefinitions { affected, .. } if affected.is_empty() =>
                vec![format!("{COUNTRY_DEFINITIONS_IMPORT_ID}:armydef.xml")],
            SemanticEditTarget::ArmyDefinitions { affected, .. } => affected
                .iter()
                .map(|identity| {
                    format!(
                        "project-country-definitions:armydef.xml:{}/{}",
                        identity.country_id, identity.army_type
                    )
                })
                .collect(),
            SemanticEditTarget::CardDefinitions {
                affected,
                related_visuals,
                ..
            } => {
                let mut entities = affected
                .iter()
                .map(|identity| {
                    format!(
                        "project-country-definitions:carddef.xml:{}/{}/{}/{}",
                        identity.country_id, identity.id, identity.related_army_id, identity.name
                    )
                })
                .collect::<Vec<_>>();
                if let Some(related) = related_visuals {
                    entities.extend(
                        related
                            .after_contract
                            .files
                            .keys()
                            .filter(|file_name| {
                                related.before_contract.files.get(*file_name)
                                    != related.after_contract.files.get(*file_name)
                            })
                            .map(|file_name| format!("project-country-visuals:{file_name}")),
                    );
                }
                entities
            }
            SemanticEditTarget::CardUi { before, after, .. } => {
                let mut entities = vec!["project-card-ui:layout".into()];
                let paths = before
                    .assets
                    .iter()
                    .map(|asset| asset.path.as_str())
                    .chain(after.assets.iter().map(|asset| asset.path.as_str()))
                    .collect::<BTreeSet<_>>();
                entities.extend(paths.into_iter().filter_map(|path| {
                    let before_asset = before.assets.iter().find(|asset| asset.path == path);
                    let after_asset = after.assets.iter().find(|asset| asset.path == path);
                    (before_asset != after_asset).then(|| format!("project-card-ui:{path}"))
                }));
                entities
            }
            SemanticEditTarget::MainHud { before, after, .. } => {
                let mut entities = vec!["project-main-hud:layout".into()];
                let paths = before
                    .assets
                    .iter()
                    .map(|asset| asset.path.as_str())
                    .chain(after.assets.iter().map(|asset| asset.path.as_str()))
                    .collect::<BTreeSet<_>>();
                entities.extend(paths.into_iter().filter_map(|path| {
                    let before_asset = before.assets.iter().find(|asset| asset.path == path);
                    let after_asset = after.assets.iter().find(|asset| asset.path == path);
                    (before_asset != after_asset).then(|| format!("project-main-hud:{path}"))
                }));
                entities
            }
            SemanticEditTarget::MainMenuBackgrounds { before, after } => {
                let paths = before
                    .files
                    .keys()
                    .chain(after.files.keys())
                    .collect::<BTreeSet<_>>();
                paths
                    .into_iter()
                    .filter(|path| before.files.get(*path) != after.files.get(*path))
                    .map(|path| format!("project-main-menu-backgrounds:{path}"))
                    .collect()
            }
            SemanticEditTarget::MainMenuTitleAtlases { before, after } => {
                changed_managed_file_entities(
                    MAIN_MENU_TITLE_ATLASES_IMPORT_ID,
                    &before.files,
                    &after.files,
                )
            }
            SemanticEditTarget::GeneralPortraits { before, after } => {
                changed_managed_file_entities(
                    GENERAL_PORTRAITS_IMPORT_ID,
                    &before.contract.files,
                    &after.contract.files,
                )
            }
            SemanticEditTarget::CountryVisuals { before, after, .. } => {
                changed_managed_file_entities(
                    COUNTRY_VISUALS_IMPORT_ID,
                    &before.files,
                    &after.files,
                )
            }
            SemanticEditTarget::CommanderDefinitions { .. } => vec![format!(
                "{COMMANDER_DEFINITIONS_IMPORT_ID}:{}",
                adapters::COMMANDER_DEFINITIONS_FILE
            )],
            SemanticEditTarget::CommanderIdentityRename {
                related_scenarios,
                related_tutorial,
                related_string_tables,
                ..
            } => {
                let mut entities = vec![
                    format!(
                        "{COMMANDER_DEFINITIONS_IMPORT_ID}:{}",
                        adapters::COMMANDER_DEFINITIONS_FILE
                    ),
                    format!(
                        "{GENERAL_PORTRAITS_IMPORT_ID}:{}",
                        adapters::GENERAL_PORTRAITS_CONFIG_FILE
                    ),
                ];
                entities.extend(related_scenarios.iter().map(|related| {
                    format!("scenario:{}:commander-references", related.after.id)
                }));
                if related_tutorial.is_some() {
                    entities.push(format!(
                        "{TUTORIAL_COMMANDER_REFERENCES_IMPORT_ID}:{}",
                        adapters::TUTORIAL_SCENARIO_FILE
                    ));
                }
                if let Some(related) = related_string_tables {
                    entities.extend(changed_string_table_entities(
                        &related.before.project,
                        &related.after.project,
                    ));
                }
                entities
            }
            SemanticEditTarget::CampaignCardAtlases {
                before,
                after,
                related_string_tables,
                ..
            } => {
                let mut entities = changed_managed_file_entities(
                    CAMPAIGN_CARD_ATLASES_IMPORT_ID,
                    &before.files,
                    &after.files,
                );
                if let Some(related) = related_string_tables {
                    entities.extend(changed_string_table_entities(
                        &related.before.project,
                        &related.after.project,
                    ));
                }
                entities
            }
            SemanticEditTarget::BattleEntryAtlases { before, after } => {
                changed_managed_file_entities(
                    BATTLE_ENTRY_ATLASES_IMPORT_ID,
                    &before.files,
                    &after.files,
                )
            }
            SemanticEditTarget::BattlePresentation { before, after } => {
                let before_keys = before
                    .battles
                    .iter()
                    .map(|battle| (battle.series.as_str(), battle.level))
                    .collect::<BTreeSet<_>>();
                let after_keys = after
                    .battles
                    .iter()
                    .map(|battle| (battle.series.as_str(), battle.level))
                    .collect::<BTreeSet<_>>();
                before_keys
                    .union(&after_keys)
                    .filter_map(|(series, level)| {
                        let before_battle = before
                            .battles
                            .iter()
                            .find(|battle| battle.series == *series && battle.level == *level);
                        let after_battle = after
                            .battles
                            .iter()
                            .find(|battle| battle.series == *series && battle.level == *level);
                        (before_battle != after_battle).then(|| {
                            format!(
                                "{BATTLE_PRESENTATION_IMPORT_ID}:{}:{series}:{level}",
                                adapters::BATTLE_PRESENTATION_FILE
                            )
                        })
                    })
                    .collect()
            }
            SemanticEditTarget::ConquestList { .. } => {
                vec![format!(
                    "{CONQUEST_LIST_IMPORT_ID}:{}",
                    adapters::CONQUEST_LIST_FILE
                )]
            }
            SemanticEditTarget::SoundEffects { before, after } => before.keys().chain(after.keys())
                .collect::<BTreeSet<_>>().into_iter()
                .filter(|path| before.get(*path) != after.get(*path))
                .map(|path| format!("{}:{path}", self.import_id)).collect(),
            SemanticEditTarget::BattleMusic { before, after } => {
                let paths = before
                    .files
                    .keys()
                    .chain(after.files.keys())
                    .collect::<BTreeSet<_>>();
                paths
                    .into_iter()
                    .filter(|path| before.files.get(*path) != after.files.get(*path))
                    .map(|path| format!("project-battle-music:{path}"))
                    .collect()
            }
            SemanticEditTarget::MapDisplay { .. } => {
                vec![format!(
                    "{MAP_DISPLAY_IMPORT_ID}:{}",
                    adapters::MAP_DISPLAY_FILE
                )]
            }
            SemanticEditTarget::GameplayRules { .. } => vec![GAMEPLAY_RULES_IMPORT_ID.into()],
            SemanticEditTarget::CountryProfiles { related_visuals, related_scenarios, .. } => {
                let mut entities = vec![format!(
                    "{COUNTRY_PROFILES_IMPORT_ID}:{}",
                    adapters::COUNTRY_PROFILES_FILE
                )];
                if let Some(related) = related_visuals {
                    entities.extend(related.after_contract.files.keys()
                        .filter(|name| related.before_contract.files.get(*name) != related.after_contract.files.get(*name))
                        .map(|name| format!("{COUNTRY_VISUALS_IMPORT_ID}:{name}")));
                }
                entities.extend(related_scenarios.iter().map(|related|
                    format!("scenario:{}:countries", related.after.id)));
                entities
            }
            SemanticEditTarget::MapObjectScale { .. } => {
                vec![format!(
                    "{MAP_OBJECT_SCALE_IMPORT_ID}:{}",
                    adapters::MAP_OBJECT_SCALE_FILE
                )]
            }
            SemanticEditTarget::AssetLibrary { before, after } => changed_managed_file_entities(
                ASSET_LIBRARY_IMPORT_ID,
                &before.files,
                &after.files,
            ),
            SemanticEditTarget::AppIcons { before, after } => {
                changed_managed_file_entities(APP_ICONS_IMPORT_ID, &before.files, &after.files)
            }
            SemanticEditTarget::AppNames { before, after } => {
                changed_managed_file_entities(APP_NAMES_IMPORT_ID, &before.files, &after.files)
            }
            SemanticEditTarget::AppBuildIdentity { before, after } => {
                changed_managed_file_entities(
                    APP_BUILD_IDENTITY_IMPORT_ID,
                    &before.files,
                    &after.files,
                )
            }
            SemanticEditTarget::MedalRules { .. } => {
                vec![format!(
                    "{MEDAL_RULES_IMPORT_ID}:{}",
                    adapters::MEDAL_RULES_FILE
                )]
            }
            SemanticEditTarget::StringTables { before, after, .. } => {
                changed_string_table_entities(before, after)
            }
            SemanticEditTarget::EventDocument {
                after,
                affected_asset,
                affected_trigger,
                ..
            } => {
                if let Some(trigger) = affected_trigger {
                    vec![format!(
                        "scenario-events:trigger:{}:{}:{}",
                        trigger.scenario_index, trigger.event_index, trigger.event_id
                    )]
                } else {
                    affected_asset.as_ref().map_or_else(
                        || vec![format!("scenario-events:{}", after.file_name)],
                        |path| vec![format!("scenario-events:asset:{path}")],
                    )
                }
            }
        }
    }

    pub(super) fn spatial_mutation(&self) -> SpatialMutation {
        match &self.target {
            SemanticEditTarget::Map {
                map_id,
                edit: MapSemanticEditTarget::RasterCells { .. },
                ..
            } => SpatialMutation::Raster { map_id: *map_id },
            SemanticEditTarget::Map {
                map_id,
                edit: MapSemanticEditTarget::WrapX { .. },
                ..
            } => SpatialMutation::MapWrapX { map_id: *map_id },
            SemanticEditTarget::Map {
                map_id,
                edit: MapSemanticEditTarget::Resize { .. },
                ..
            } => SpatialMutation::Resize { map_id: *map_id },
            _ => SpatialMutation::PreserveRaster,
        }
    }

    pub(super) fn dirty_chunks(&self) -> Vec<DirtyChunk> {
        match &self.target {
            SemanticEditTarget::Map { dirty_chunks, .. } => dirty_chunks.clone(),
            SemanticEditTarget::ScenarioLifecycle { .. }
            | SemanticEditTarget::ScenarioArea { .. }
            | SemanticEditTarget::ScenarioAreaEnable { .. }
            | SemanticEditTarget::ScenarioAreaBrush { .. }
            | SemanticEditTarget::ScenarioAreaBatch { .. }
            | SemanticEditTarget::ScenarioDialogues { .. }
            | SemanticEditTarget::ScenarioDiplomacy { .. }
            | SemanticEditTarget::ScenarioMaintenance { .. }
            | SemanticEditTarget::ScenarioTax { .. }
            | SemanticEditTarget::ScenarioWorldWrap { .. }
            | SemanticEditTarget::ScenarioCountries { .. }
            | SemanticEditTarget::ArmyDefinitions { .. }
            | SemanticEditTarget::CardDefinitions { .. }
            | SemanticEditTarget::CardUi { .. }
            | SemanticEditTarget::MainHud { .. }
            | SemanticEditTarget::MainMenuBackgrounds { .. }
            | SemanticEditTarget::MainMenuTitleAtlases { .. }
            | SemanticEditTarget::GeneralPortraits { .. }
            | SemanticEditTarget::CountryVisuals { .. }
            | SemanticEditTarget::CommanderDefinitions { .. }
            | SemanticEditTarget::CommanderIdentityRename { .. }
            | SemanticEditTarget::CampaignCardAtlases { .. }
            | SemanticEditTarget::BattleEntryAtlases { .. }
            | SemanticEditTarget::BattlePresentation { .. }
            | SemanticEditTarget::ConquestList { .. }
            | SemanticEditTarget::BattleMusic { .. }
            | SemanticEditTarget::SoundEffects { .. }
            | SemanticEditTarget::GameplayRules { .. }
            | SemanticEditTarget::MapDisplay { .. }
            | SemanticEditTarget::CountryProfiles { .. }
            | SemanticEditTarget::MapObjectScale { .. }
            | SemanticEditTarget::AssetLibrary { .. }
            | SemanticEditTarget::AppIcons { .. }
            | SemanticEditTarget::AppNames { .. }
            | SemanticEditTarget::AppBuildIdentity { .. }
            | SemanticEditTarget::MedalRules { .. }
            | SemanticEditTarget::StringTables { .. }
            | SemanticEditTarget::EventDocument { .. } => Vec::new(),
        }
    }

    pub(super) fn map_presentation_update(&self, use_after: bool) -> Vec<MapPresentationUpdate> {
        match &self.target {
            SemanticEditTarget::Map {
                map_id,
                edit: MapSemanticEditTarget::Presentation { before, after },
                ..
            } => vec![MapPresentationUpdate {
                import_id: self.import_id.clone(),
                map_id: *map_id,
                presentation: if use_after {
                    after.as_ref().clone()
                } else {
                    before.as_ref().clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn map_annotation_update(&self, use_after: bool) -> Vec<MapAnnotationUpdate> {
        match &self.target {
            SemanticEditTarget::Map {
                map_id,
                edit: MapSemanticEditTarget::Annotations {
                    before,
                    after,
                    before_assets,
                    after_assets,
                },
                ..
            } => vec![MapAnnotationUpdate {
                import_id: self.import_id.clone(),
                map_id: *map_id,
                annotations: if use_after {
                    after.clone()
                } else {
                    before.clone()
                },
                annotation_assets: if use_after {
                    after_assets.clone()
                } else {
                    before_assets.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn map_wrap_x_update(&self, use_after: bool) -> Vec<MapWrapXUpdate> {
        match &self.target {
            SemanticEditTarget::Map {
                map_id,
                edit: MapSemanticEditTarget::WrapX { before, after },
                ..
            } => vec![MapWrapXUpdate {
                import_id: self.import_id.clone(),
                map_id: *map_id,
                wrap_x: if use_after { *after } else { *before },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn scenario_area_update(&self, use_after: bool) -> Vec<ScenarioAreaUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioArea {
                scenario_id,
                before,
                after,
                ..
            } => vec![ScenarioAreaUpdate {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                area: if use_after {
                    after.as_ref().clone()
                } else {
                    before.as_ref().clone()
                },
            }],
            SemanticEditTarget::ScenarioCountries {
                scenario_id,
                before_areas,
                after_areas,
                ..
            } => (if use_after { after_areas } else { before_areas })
                .iter()
                .cloned()
                .map(|area| ScenarioAreaUpdate {
                    import_id: self.import_id.clone(),
                    scenario_id: scenario_id.clone(),
                    area,
                })
                .collect(),
            SemanticEditTarget::ScenarioAreaBrush {
                scenario_id,
                before_areas,
                after_areas,
                ..
            }
            | SemanticEditTarget::ScenarioAreaBatch {
                scenario_id,
                before_areas,
                after_areas,
                ..
            } => {
                let target = if use_after { after_areas } else { before_areas };
                target
                    .iter()
                    .filter(|(area_id, area)| {
                        area.is_some()
                            && before_areas.get(area_id) != after_areas.get(area_id)
                    })
                    .filter_map(|(_, area)| area.clone())
                    .map(|area| ScenarioAreaUpdate {
                        import_id: self.import_id.clone(),
                        scenario_id: scenario_id.clone(),
                        area,
                    })
                    .collect()
            }
            SemanticEditTarget::Map { .. }
            | SemanticEditTarget::ScenarioLifecycle { .. }
            | SemanticEditTarget::ScenarioAreaEnable { .. }
            | SemanticEditTarget::ScenarioDialogues { .. }
            | SemanticEditTarget::ScenarioDiplomacy { .. }
            | SemanticEditTarget::ScenarioMaintenance { .. }
            | SemanticEditTarget::ScenarioTax { .. }
            | SemanticEditTarget::ScenarioWorldWrap { .. }
            | SemanticEditTarget::ArmyDefinitions { .. }
            | SemanticEditTarget::CardDefinitions { .. }
            | SemanticEditTarget::CardUi { .. }
            | SemanticEditTarget::MainHud { .. }
            | SemanticEditTarget::MainMenuBackgrounds { .. }
            | SemanticEditTarget::MainMenuTitleAtlases { .. }
            | SemanticEditTarget::GeneralPortraits { .. }
            | SemanticEditTarget::CountryVisuals { .. }
            | SemanticEditTarget::CommanderDefinitions { .. }
            | SemanticEditTarget::CommanderIdentityRename { .. }
            | SemanticEditTarget::CampaignCardAtlases { .. }
            | SemanticEditTarget::BattleEntryAtlases { .. }
            | SemanticEditTarget::BattlePresentation { .. }
            | SemanticEditTarget::ConquestList { .. }
            | SemanticEditTarget::BattleMusic { .. }
            | SemanticEditTarget::SoundEffects { .. }
            | SemanticEditTarget::GameplayRules { .. }
            | SemanticEditTarget::MapDisplay { .. }
            | SemanticEditTarget::CountryProfiles { .. }
            | SemanticEditTarget::MapObjectScale { .. }
            | SemanticEditTarget::AssetLibrary { .. }
            | SemanticEditTarget::AppIcons { .. }
            | SemanticEditTarget::AppNames { .. }
            | SemanticEditTarget::AppBuildIdentity { .. }
            | SemanticEditTarget::MedalRules { .. }
            | SemanticEditTarget::StringTables { .. }
            | SemanticEditTarget::EventDocument { .. } => Vec::new(),
        }
    }

    pub(super) fn scenario_area_removal(&self, use_after: bool) -> Vec<ScenarioAreaRemoval> {
        let (scenario_id, before_areas, after_areas) = match &self.target {
            SemanticEditTarget::ScenarioAreaBrush {
                scenario_id,
                before_areas,
                after_areas,
                ..
            }
            | SemanticEditTarget::ScenarioAreaBatch {
                scenario_id,
                before_areas,
                after_areas,
                ..
            } => (scenario_id, before_areas, after_areas),
            _ => return Vec::new(),
        };
        let target = if use_after { after_areas } else { before_areas };
        target
            .iter()
            .filter(|(area_id, area)| {
                area.is_none() && before_areas.get(area_id) != after_areas.get(area_id)
            })
            .map(|(&area_id, _)| ScenarioAreaRemoval {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                area_id,
            })
            .collect()
    }

    pub(super) fn scenario_area_enable_update(&self, use_after: bool) -> Vec<ScenarioAreaEnableUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioAreaEnable {
                scenario_id,
                area_id,
                before,
                after,
                before_eligibility,
                after_eligibility,
                ..
            } => {
                let (state, eligibility) = if use_after {
                    (after.as_ref(), after_eligibility)
                } else {
                    (before.as_ref(), before_eligibility)
                };
                vec![ScenarioAreaEnableUpdate {
                    import_id: self.import_id.clone(),
                    scenario_id: scenario_id.clone(),
                    area_id: *area_id,
                    enabled: state
                        .is_enabled(*area_id)
                        .expect("语义历史中的地块 ID 必须存在于目标启用表"),
                    enabled_area_count: state.enabled_area_count,
                    eligibility: eligibility.clone(),
                }]
            }
            SemanticEditTarget::ScenarioAreaBrush {
                scenario_id,
                area_ids,
                before_area_enable,
                after_area_enable,
                before_eligibility,
                after_eligibility,
                ..
            }
            | SemanticEditTarget::ScenarioAreaBatch {
                scenario_id,
                area_ids,
                before_area_enable,
                after_area_enable,
                before_eligibility,
                after_eligibility,
                ..
            } => {
                let (state, eligibility) = if use_after {
                    (after_area_enable.as_ref(), after_eligibility)
                } else {
                    (before_area_enable.as_ref(), before_eligibility)
                };
                area_ids
                    .iter()
                    .copied()
                    .filter(|area_id| {
                        before_area_enable.is_enabled(*area_id)
                            != after_area_enable.is_enabled(*area_id)
                    })
                    .map(|area_id| ScenarioAreaEnableUpdate {
                        import_id: self.import_id.clone(),
                        scenario_id: scenario_id.clone(),
                        area_id,
                        enabled: state
                            .is_enabled(area_id)
                            .expect("语义历史中的批量地块必须存在于目标启用表"),
                        enabled_area_count: state.enabled_area_count,
                        eligibility: eligibility.clone(),
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn scenario_country_update(&self, use_after: bool) -> Vec<ScenarioCountryRosterUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioCountries {
                scenario_id,
                before,
                after,
                ..
            } => vec![ScenarioCountryRosterUpdate {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                countries: if use_after {
                    after.to_vec()
                } else {
                    before.to_vec()
                },
            }],
            SemanticEditTarget::CommanderIdentityRename {
                related_scenarios,
                ..
            } => related_scenarios
                .iter()
                .map(|related| ScenarioCountryRosterUpdate {
                    import_id: related.import_id.clone(),
                    scenario_id: related.after.id.clone(),
                    countries: if use_after {
                        related.after.countries.clone()
                    } else {
                        related.before.countries.clone()
                    },
                })
                .collect(),
            SemanticEditTarget::CountryProfiles { related_scenarios, .. } => related_scenarios.iter()
                .map(|related| ScenarioCountryRosterUpdate {
                    import_id: related.import_id.clone(), scenario_id: related.after.id.clone(),
                    countries: if use_after { related.after.countries.clone() } else { related.before.countries.clone() },
                }).collect(),
            SemanticEditTarget::Map { .. }
            | SemanticEditTarget::ScenarioLifecycle { .. }
            | SemanticEditTarget::ScenarioArea { .. }
            | SemanticEditTarget::ScenarioAreaEnable { .. }
            | SemanticEditTarget::ScenarioAreaBrush { .. }
            | SemanticEditTarget::ScenarioAreaBatch { .. }
            | SemanticEditTarget::ScenarioDialogues { .. }
            | SemanticEditTarget::ScenarioDiplomacy { .. }
            | SemanticEditTarget::ScenarioMaintenance { .. }
            | SemanticEditTarget::ScenarioTax { .. }
            | SemanticEditTarget::ScenarioWorldWrap { .. }
            | SemanticEditTarget::ArmyDefinitions { .. }
            | SemanticEditTarget::CardDefinitions { .. }
            | SemanticEditTarget::CardUi { .. }
            | SemanticEditTarget::MainHud { .. }
            | SemanticEditTarget::MainMenuBackgrounds { .. }
            | SemanticEditTarget::MainMenuTitleAtlases { .. }
            | SemanticEditTarget::GeneralPortraits { .. }
            | SemanticEditTarget::CountryVisuals { .. }
            | SemanticEditTarget::CommanderDefinitions { .. }
            | SemanticEditTarget::CampaignCardAtlases { .. }
            | SemanticEditTarget::BattleEntryAtlases { .. }
            | SemanticEditTarget::BattlePresentation { .. }
            | SemanticEditTarget::ConquestList { .. }
            | SemanticEditTarget::BattleMusic { .. }
            | SemanticEditTarget::SoundEffects { .. }
            | SemanticEditTarget::GameplayRules { .. }
            | SemanticEditTarget::MapDisplay { .. }
            | SemanticEditTarget::MapObjectScale { .. }
            | SemanticEditTarget::AssetLibrary { .. }
            | SemanticEditTarget::AppIcons { .. }
            | SemanticEditTarget::AppNames { .. }
            | SemanticEditTarget::AppBuildIdentity { .. }
            | SemanticEditTarget::MedalRules { .. }
            | SemanticEditTarget::StringTables { .. }
            | SemanticEditTarget::EventDocument { .. } => Vec::new(),
        }
    }

    pub(super) fn scenario_dialogue_update(&self, use_after: bool) -> Vec<ScenarioDialogueUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioDialogues {
                scenario_id,
                before,
                after,
                ..
            } => vec![ScenarioDialogueUpdate {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                dialogues: if use_after {
                    after.to_vec()
                } else {
                    before.to_vec()
                },
            }],
            SemanticEditTarget::CommanderIdentityRename {
                related_scenarios,
                ..
            } => related_scenarios
                .iter()
                .map(|related| ScenarioDialogueUpdate {
                    import_id: related.import_id.clone(),
                    scenario_id: related.after.id.clone(),
                    dialogues: if use_after {
                        related.after.dialogues.clone()
                    } else {
                        related.before.dialogues.clone()
                    },
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn scenario_diplomacy_update(&self, use_after: bool) -> Vec<ScenarioDiplomacyUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioCountries { scenario_id, related_diplomacy: Some(values), .. } => vec![ScenarioDiplomacyUpdate {
                import_id: self.import_id.clone(), scenario_id: scenario_id.clone(),
                diplomacy: if use_after { values.1.clone() } else { values.0.clone() },
            }],
            SemanticEditTarget::ScenarioDiplomacy {
                scenario_id,
                before,
                after,
                ..
            } => vec![ScenarioDiplomacyUpdate {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                diplomacy: if use_after {
                    after.as_deref().cloned()
                } else {
                    before.as_deref().cloned()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn scenario_maintenance_update(&self, use_after: bool) -> Vec<ScenarioMaintenanceUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioMaintenance {
                scenario_id,
                before,
                after,
                before_inheritance,
                after_inheritance,
                ..
            } => vec![ScenarioMaintenanceUpdate {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                maintenance: if use_after {
                    after.clone()
                } else {
                    before.clone()
                },
                rule_inheritance: if use_after {
                    *after_inheritance
                } else {
                    *before_inheritance
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn scenario_tax_update(&self, use_after: bool) -> Vec<ScenarioTaxUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioTax {
                scenario_id,
                before,
                after,
                ..
            } => vec![ScenarioTaxUpdate {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                tax_rules: if use_after {
                    after.as_ref().clone()
                } else {
                    before.as_ref().clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn scenario_world_wrap_update(&self, use_after: bool) -> Vec<ScenarioWorldWrapUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioWorldWrap {
                scenario_id,
                before,
                after,
                before_inheritance,
                after_inheritance,
                eligibility,
                ..
            } => vec![ScenarioWorldWrapUpdate {
                import_id: self.import_id.clone(),
                scenario_id: scenario_id.clone(),
                enabled: if use_after { *after } else { *before },
                rule_inheritance: if use_after {
                    *after_inheritance
                } else {
                    *before_inheritance
                },
                eligibility: eligibility.clone(),
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn scenario_lifecycle_update(&self, use_after: bool) -> Vec<ScenarioLifecycleUpdate> {
        let SemanticEditTarget::ScenarioLifecycle {
            identity,
            before,
            after,
            ..
        } = &self.target
        else {
            return Vec::new();
        };
        let (previous, target) = if use_after {
            (before, after)
        } else {
            (after, before)
        };
        let (action, imported) = match (previous, target) {
            (ScenarioLifecycleVersion::Absent(_), ScenarioLifecycleVersion::Present(value)) => {
                let action = if use_after {
                    ScenarioLifecycleAction::Created
                } else {
                    ScenarioLifecycleAction::Restored
                };
                (action, Some(value.as_ref()))
            }
            (ScenarioLifecycleVersion::Present(_), ScenarioLifecycleVersion::Absent(_)) => {
                (ScenarioLifecycleAction::Deleted, None)
            }
            (ScenarioLifecycleVersion::Present(_), ScenarioLifecycleVersion::Present(value)) => {
                (ScenarioLifecycleAction::Restored, Some(value.as_ref()))
            }
            _ => return Vec::new(),
        };
        let scenario = imported.map(|value| value.scenario.clone());
        let world_wrap_eligibility =
            imported.map(|value| value.world_wrap_eligibility.clone());
        let area_enable_state = imported.and_then(|value| value.area_enable_state.clone());
        let source_path = imported.map(|value| value.source_path.to_string_lossy().into_owned());
        let working_copy_path = imported
            .map(|value| value.working_copy_path.to_string_lossy().into_owned());
        let resource = imported.map(|value| {
            scenario_lifecycle::scenario_resource_descriptor(
                identity,
                &value.working_copy_path,
            )
        });
        let capabilities = imported.map_or_else(Vec::new, |value| {
            scenario_capabilities(
                value.scenario.mode,
                &value.world_wrap_eligibility,
                value.area_enable_state.as_ref(),
            )
        });
        vec![ScenarioLifecycleUpdate {
            action,
            import_id: self.import_id.clone(),
            scenario_id: identity.scenario_id.clone(),
            file_name: identity.file_name.clone(),
            mode: identity.mode,
            map_id: imported.map_or(identity.map_id, |value| value.scenario.map_id),
            present: scenario.is_some(),
            source_path,
            working_copy_path,
            resource,
            capabilities,
            scenario,
            world_wrap_eligibility,
            area_enable_state,
        }]
    }

    pub(super) fn event_document_update(&self, use_after: bool) -> Vec<EventDocumentUpdate> {
        match &self.target {
            SemanticEditTarget::ScenarioCountries {
                related_event: Some(related_event),
                ..
            } if related_event.before != related_event.after => vec![EventDocumentUpdate {
                import_id: related_event.import_id.clone(),
                document: if use_after {
                    related_event.after.as_ref().clone()
                } else {
                    related_event.before.as_ref().clone()
                },
            }],
            SemanticEditTarget::ScenarioLifecycle {
                related_events: Some(related),
                ..
            } if related.before.document != related.after.document => {
                vec![EventDocumentUpdate {
                    import_id: related.import_id.clone(),
                    document: if use_after {
                        related.after.document.clone()
                    } else {
                        related.before.document.clone()
                    },
                }]
            }
            SemanticEditTarget::EventDocument { before, after, .. } if before != after => {
                vec![EventDocumentUpdate {
                    import_id: self.import_id.clone(),
                    document: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn event_trigger_update(&self, use_after: bool) -> Vec<EventTriggerUpdate> {
        match &self.target {
            SemanticEditTarget::EventDocument {
                affected_trigger: Some(trigger),
                ..
            } => vec![EventTriggerUpdate {
                import_id: self.import_id.clone(),
                scenario_index: trigger.scenario_index,
                event_index: trigger.event_index,
                rules: if use_after {
                    trigger.after.clone()
                } else {
                    trigger.before.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn event_asset_update(&self, use_after: bool) -> Vec<EventAssetInventoryUpdate> {
        match &self.target {
            SemanticEditTarget::EventDocument {
                before_contract,
                after_contract,
                ..
            } if before_contract.assets != after_contract.assets => {
                vec![EventAssetInventoryUpdate {
                    import_id: self.import_id.clone(),
                    assets: if use_after {
                        after_contract.assets.clone()
                    } else {
                        before_contract.assets.clone()
                    },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn event_popup_layout_update(&self, use_after: bool) -> Vec<EventPopupLayoutUpdate> {
        match &self.target {
            SemanticEditTarget::EventDocument {
                before_popup_layout,
                after_popup_layout,
                ..
            } if before_popup_layout != after_popup_layout => vec![EventPopupLayoutUpdate {
                import_id: self.import_id.clone(),
                layout: if use_after {
                    after_popup_layout.as_deref().cloned()
                } else {
                    before_popup_layout.as_deref().cloned()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn army_definition_update(&self, use_after: bool) -> Vec<ArmyDefinitionUpdate> {
        match &self.target {
            SemanticEditTarget::ArmyDefinitions { before, after, .. } => {
                vec![ArmyDefinitionUpdate {
                    import_id: COUNTRY_DEFINITIONS_IMPORT_ID.into(),
                    catalog: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            SemanticEditTarget::ScenarioCountries {
                related_definitions: Some(related),
                ..
            } => vec![ArmyDefinitionUpdate {
                import_id: COUNTRY_DEFINITIONS_IMPORT_ID.into(),
                catalog: if use_after {
                    related.after_armies.clone()
                } else {
                    related.before_armies.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn card_definition_update(&self, use_after: bool) -> Vec<CardDefinitionUpdate> {
        match &self.target {
            SemanticEditTarget::CardDefinitions { before, after, .. } => {
                vec![CardDefinitionUpdate {
                    import_id: COUNTRY_DEFINITIONS_IMPORT_ID.into(),
                    catalog: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            SemanticEditTarget::ScenarioCountries {
                related_definitions: Some(related),
                ..
            } => vec![CardDefinitionUpdate {
                import_id: COUNTRY_DEFINITIONS_IMPORT_ID.into(),
                catalog: if use_after {
                    related.after_cards.clone()
                } else {
                    related.before_cards.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn card_ui_update(&self, use_after: bool) -> Vec<CardUiProjectUpdate> {
        match &self.target {
            SemanticEditTarget::CardUi { before, after, .. } => vec![CardUiProjectUpdate {
                import_id: CARD_UI_IMPORT_ID.into(),
                project: if use_after {
                    after.as_ref().clone()
                } else {
                    before.as_ref().clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn main_hud_update(&self, use_after: bool) -> Vec<MainHudProjectUpdate> {
        match &self.target {
            SemanticEditTarget::MainHud { before, after, .. } => vec![MainHudProjectUpdate {
                import_id: MAIN_HUD_IMPORT_ID.into(),
                project: if use_after {
                    after.as_ref().clone()
                } else {
                    before.as_ref().clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn main_menu_background_update(&self, use_after: bool) -> Vec<MainMenuBackgroundProjectUpdate> {
        match &self.target {
            SemanticEditTarget::MainMenuBackgrounds { before, after } => {
                vec![MainMenuBackgroundProjectUpdate {
                    import_id: MAIN_MENU_BACKGROUNDS_IMPORT_ID.into(),
                    project: if use_after {
                        after.project.clone()
                    } else {
                        before.project.clone()
                    },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn main_menu_title_atlas_update(
        &self,
        use_after: bool,
    ) -> Vec<MainMenuTitleAtlasProjectUpdate> {
        match &self.target {
            SemanticEditTarget::MainMenuTitleAtlases { before, after } => {
                vec![MainMenuTitleAtlasProjectUpdate {
                    import_id: MAIN_MENU_TITLE_ATLASES_IMPORT_ID.into(),
                    project: if use_after {
                        after.project.clone()
                    } else {
                        before.project.clone()
                    },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn general_portrait_update(&self, use_after: bool) -> Vec<GeneralPortraitProjectUpdate> {
        match &self.target {
            SemanticEditTarget::GeneralPortraits { before, after } => {
                vec![GeneralPortraitProjectUpdate {
                    import_id: GENERAL_PORTRAITS_IMPORT_ID.into(),
                    project: if use_after {
                        after.project.clone()
                    } else {
                        before.project.clone()
                    },
                }]
            }
            SemanticEditTarget::CommanderIdentityRename {
                related_portrait,
                ..
            } => vec![GeneralPortraitProjectUpdate {
                import_id: GENERAL_PORTRAITS_IMPORT_ID.into(),
                project: if use_after {
                    related_portrait.after.project.clone()
                } else {
                    related_portrait.before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn country_visual_update(&self, use_after: bool) -> Vec<CountryVisualProjectUpdate> {
        match &self.target {
            SemanticEditTarget::CountryVisuals {
                before_project,
                after_project,
                ..
            } => vec![CountryVisualProjectUpdate {
                import_id: COUNTRY_VISUALS_IMPORT_ID.into(),
                project: if use_after {
                    after_project.as_ref().clone()
                } else {
                    before_project.as_ref().clone()
                },
            }],
            SemanticEditTarget::ScenarioCountries {
                related_visuals: Some(related),
                ..
            }
            | SemanticEditTarget::CardDefinitions {
                related_visuals: Some(related),
                ..
            }
            | SemanticEditTarget::CountryProfiles {
                related_visuals: Some(related),
                ..
            } => vec![CountryVisualProjectUpdate {
                import_id: COUNTRY_VISUALS_IMPORT_ID.into(),
                project: if use_after {
                    related.after_project.clone()
                } else {
                    related.before_project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn commander_definition_update(
        &self,
        use_after: bool,
    ) -> Vec<CommanderDefinitionProjectUpdate> {
        match &self.target {
            SemanticEditTarget::CommanderDefinitions { before, after } => {
                vec![CommanderDefinitionProjectUpdate {
                    import_id: COMMANDER_DEFINITIONS_IMPORT_ID.into(),
                    project: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            SemanticEditTarget::CommanderIdentityRename { before, after, .. } => {
                vec![CommanderDefinitionProjectUpdate {
                    import_id: COMMANDER_DEFINITIONS_IMPORT_ID.into(),
                    project: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn campaign_card_atlas_update(&self, use_after: bool) -> Vec<CampaignCardAtlasProjectUpdate> {
        match &self.target {
            SemanticEditTarget::CampaignCardAtlases {
                before,
                after,
                before_metadata,
                after_metadata,
                ..
            } => {
                vec![CampaignCardAtlasProjectUpdate {
                    import_id: CAMPAIGN_CARD_ATLASES_IMPORT_ID.into(),
                    project: if use_after {
                        compose_campaign_card_project(&after.project, after_metadata)
                    } else {
                        compose_campaign_card_project(&before.project, before_metadata)
                    },
                }]
            }
            SemanticEditTarget::ScenarioLifecycle {
                related_campaign_card_atlases: Some(related),
                ..
            } => vec![CampaignCardAtlasProjectUpdate {
                import_id: CAMPAIGN_CARD_ATLASES_IMPORT_ID.into(),
                project: if use_after {
                    compose_campaign_card_project(
                        &related.after.inspection.project,
                        &related.after_metadata,
                    )
                } else {
                    compose_campaign_card_project(
                        &related.before.inspection.project,
                        &related.before_metadata,
                    )
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn battle_entry_atlas_update(&self, use_after: bool) -> Vec<BattleEntryAtlasProjectUpdate> {
        match &self.target {
            SemanticEditTarget::BattleEntryAtlases { before, after } => {
                vec![BattleEntryAtlasProjectUpdate {
                    import_id: BATTLE_ENTRY_ATLASES_IMPORT_ID.into(),
                    project: if use_after {
                        after.project.clone()
                    } else {
                        before.project.clone()
                    },
                }]
            }
            SemanticEditTarget::ScenarioLifecycle {
                related_battle_entry_atlases: Some(related),
                ..
            } => vec![BattleEntryAtlasProjectUpdate {
                import_id: BATTLE_ENTRY_ATLASES_IMPORT_ID.into(),
                project: if use_after {
                    related.after.inspection.project.clone()
                } else {
                    related.before.inspection.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn battle_presentation_update(&self, use_after: bool) -> Vec<BattlePresentationProjectUpdate> {
        match &self.target {
            SemanticEditTarget::BattlePresentation { before, after } => {
                vec![BattlePresentationProjectUpdate {
                    import_id: BATTLE_PRESENTATION_IMPORT_ID.into(),
                    project: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            SemanticEditTarget::ScenarioLifecycle {
                related_battle_presentation: Some(related),
                ..
            } => vec![BattlePresentationProjectUpdate {
                import_id: BATTLE_PRESENTATION_IMPORT_ID.into(),
                project: if use_after {
                    related.after.project.clone()
                } else {
                    related.before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn battle_music_update(&self, use_after: bool) -> Vec<BattleMusicProjectUpdate> {
        match &self.target {
            SemanticEditTarget::BattleMusic { before, after } => vec![BattleMusicProjectUpdate {
                import_id: BATTLE_MUSIC_IMPORT_ID.into(),
                project: if use_after {
                    after.project.clone()
                } else {
                    before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn map_display_update(&self, use_after: bool) -> Vec<MapDisplayProjectUpdate> {
        match &self.target {
            SemanticEditTarget::MapDisplay { before, after } => vec![MapDisplayProjectUpdate {
                import_id: MAP_DISPLAY_IMPORT_ID.into(),
                project: if use_after {
                    after.as_ref().clone()
                } else {
                    before.as_ref().clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn gameplay_rules_update(&self, use_after: bool) -> Vec<domain::GameplayRules> {
        match &self.target {
            SemanticEditTarget::GameplayRules { before, after } => vec![if use_after { after.as_ref().clone() } else { before.as_ref().clone() }],
            SemanticEditTarget::ScenarioArea { related_gameplay: Some(related), .. } => vec![if use_after { related.after.project.clone() } else { related.before.project.clone() }],
            SemanticEditTarget::ScenarioAreaBatch { related_gameplay: Some(related), .. } => vec![if use_after { related.after.project.clone() } else { related.before.project.clone() }],
            SemanticEditTarget::ScenarioLifecycle { related_gameplay: Some(related), .. } => vec![if use_after { related.after.project.clone() } else { related.before.project.clone() }],
            SemanticEditTarget::ScenarioCountries { related_gameplay: Some(related), .. } => vec![if use_after { related.after.project.clone() } else { related.before.project.clone() }],
            _ => vec![],
        }
    }

    pub(super) fn country_profile_update(
        &self,
        use_after: bool,
    ) -> Vec<CountryProfileProjectUpdate> {
        match &self.target {
            SemanticEditTarget::CountryProfiles { before, after, .. } => {
                vec![CountryProfileProjectUpdate {
                    import_id: COUNTRY_PROFILES_IMPORT_ID.into(),
                    project: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            SemanticEditTarget::ScenarioCountries { related_profiles: Some(related), .. } => {
                vec![CountryProfileProjectUpdate {
                    import_id: COUNTRY_PROFILES_IMPORT_ID.into(),
                    project: if use_after { related.after.as_ref().clone() } else { related.before.as_ref().clone() },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn map_object_scale_update(&self, use_after: bool) -> Vec<MapObjectScaleProjectUpdate> {
        match &self.target {
            SemanticEditTarget::MapObjectScale { before, after } => {
                vec![MapObjectScaleProjectUpdate {
                    import_id: MAP_OBJECT_SCALE_IMPORT_ID.into(),
                    project: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn asset_library_update(&self, use_after: bool) -> Vec<AssetLibraryProjectUpdate> {
        match &self.target {
            SemanticEditTarget::AssetLibrary { before, after } => vec![AssetLibraryProjectUpdate {
                import_id: ASSET_LIBRARY_IMPORT_ID.into(),
                project: if use_after {
                    after.project.clone()
                } else {
                    before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn conquest_list_update(&self, use_after: bool) -> Vec<ConquestListProjectUpdate> {
        match &self.target {
            SemanticEditTarget::ConquestList { before, after } => {
                vec![ConquestListProjectUpdate {
                    import_id: CONQUEST_LIST_IMPORT_ID.into(),
                    project: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            SemanticEditTarget::ScenarioLifecycle {
                related_conquest_list: Some(related),
                ..
            } => vec![ConquestListProjectUpdate {
                import_id: CONQUEST_LIST_IMPORT_ID.into(),
                project: if use_after {
                    related.after.project.clone()
                } else {
                    related.before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn app_icon_update(&self, use_after: bool) -> Vec<AppIconProjectUpdate> {
        match &self.target {
            SemanticEditTarget::AppIcons { before, after } => vec![AppIconProjectUpdate {
                import_id: APP_ICONS_IMPORT_ID.into(),
                project: if use_after {
                    after.project.clone()
                } else {
                    before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn app_name_update(&self, use_after: bool) -> Vec<AppNameProjectUpdate> {
        match &self.target {
            SemanticEditTarget::AppNames { before, after } => vec![AppNameProjectUpdate {
                import_id: APP_NAMES_IMPORT_ID.into(),
                project: if use_after {
                    after.project.clone()
                } else {
                    before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn app_build_identity_update(&self, use_after: bool) -> Vec<AppBuildIdentityProjectUpdate> {
        match &self.target {
            SemanticEditTarget::AppBuildIdentity { before, after } => {
                vec![AppBuildIdentityProjectUpdate {
                    import_id: APP_BUILD_IDENTITY_IMPORT_ID.into(),
                    project: if use_after {
                        after.project.clone()
                    } else {
                        before.project.clone()
                    },
                }]
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn medal_rule_update(&self, use_after: bool) -> Vec<MedalRulesProjectUpdate> {
        match &self.target {
            SemanticEditTarget::MedalRules { before, after } => vec![MedalRulesProjectUpdate {
                import_id: MEDAL_RULES_IMPORT_ID.into(),
                project: if use_after {
                    after.as_ref().clone()
                } else {
                    before.as_ref().clone()
                },
            }],
            _ => Vec::new(),
        }
    }

    pub(super) fn string_table_update(&self, use_after: bool) -> Vec<StringTableProjectUpdate> {
        match &self.target {
            SemanticEditTarget::StringTables { before, after, .. } => {
                vec![StringTableProjectUpdate {
                    import_id: STRING_TABLES_IMPORT_ID.into(),
                    project: if use_after {
                        after.as_ref().clone()
                    } else {
                        before.as_ref().clone()
                    },
                }]
            }
            SemanticEditTarget::CampaignCardAtlases {
                related_string_tables: Some(related),
                ..
            } => vec![StringTableProjectUpdate {
                import_id: STRING_TABLES_IMPORT_ID.into(),
                project: if use_after {
                    related.after.project.clone()
                } else {
                    related.before.project.clone()
                },
            }],
            SemanticEditTarget::ScenarioDialogues {
                related_string_tables: Some(related),
                ..
            } => vec![StringTableProjectUpdate {
                import_id: STRING_TABLES_IMPORT_ID.into(),
                project: if use_after {
                    related.after.project.clone()
                } else {
                    related.before.project.clone()
                },
            }],
            SemanticEditTarget::ScenarioLifecycle {
                related_string_tables: Some(related),
                ..
            } => vec![StringTableProjectUpdate {
                import_id: STRING_TABLES_IMPORT_ID.into(),
                project: if use_after {
                    related.after.inspection.project.clone()
                } else {
                    related.before.inspection.project.clone()
                },
            }],
            SemanticEditTarget::CommanderIdentityRename {
                related_string_tables: Some(related),
                ..
            } => vec![StringTableProjectUpdate {
                import_id: STRING_TABLES_IMPORT_ID.into(),
                project: if use_after {
                    related.after.project.clone()
                } else {
                    related.before.project.clone()
                },
            }],
            _ => Vec::new(),
        }
    }
}

pub(super) fn changed_string_table_entities(
    before: &CanonicalStringTableProject,
    after: &CanonicalStringTableProject,
) -> Vec<String> {
    let before_values = before
        .documents
        .iter()
        .flat_map(|document| {
            document.entries.iter().map(move |entry| {
                (
                    (document.file_name.as_str(), entry.key.as_str()),
                    entry.value.as_str(),
                )
            })
        })
        .collect::<BTreeMap<_, _>>();
    let after_values = after
        .documents
        .iter()
        .flat_map(|document| {
            document.entries.iter().map(move |entry| {
                (
                    (document.file_name.as_str(), entry.key.as_str()),
                    entry.value.as_str(),
                )
            })
        })
        .collect::<BTreeMap<_, _>>();
    before_values
        .keys()
        .chain(after_values.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|coordinate| before_values.get(coordinate) != after_values.get(coordinate))
        .map(|(file_name, key)| format!("{STRING_TABLES_IMPORT_ID}:{file_name}:{key}"))
        .collect()
}

pub(super) fn changed_managed_file_entities<T: PartialEq>(
    resource_id: &str,
    before: &BTreeMap<String, T>,
    after: &BTreeMap<String, T>,
) -> Vec<String> {
    before
        .keys()
        .chain(after.keys())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|path| before.get(*path) != after.get(*path))
        .map(|path| format!("{resource_id}:{path}"))
        .collect()
}

pub(super) fn paths_refer_to_same_file(left: &Path, right: &Path) -> bool {
    match (fs::canonicalize(left), fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => {
            #[cfg(windows)]
            {
                left.to_string_lossy()
                    .eq_ignore_ascii_case(&right.to_string_lossy())
            }
            #[cfg(not(windows))]
            {
                left == right
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum EditDirection {
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum SpatialMutation {
    PreserveRaster,
    Raster { map_id: u32 },
    Resize { map_id: u32 },
    MapWrapX { map_id: u32 },
}

#[derive(Debug, Clone)]
pub(super) enum BattleEntryAtlasMutation {
    Button { source_path: PathBuf },
    Title {
        locale: BattleEntryTitleLocale,
        source_path: PathBuf,
    },
    GeneratedTitle {
        locale: BattleEntryTitleLocale,
        source: BattleEntryTitleTextSource,
        title_text: String,
        expected_sprite: Box<CanonicalBattleEntrySprite>,
        template_sprite: Box<CanonicalBattleEntrySprite>,
        renderer_identity: String,
        png_bytes: Vec<u8>,
    },
    RemoveOrphan,
}

pub(super) fn battle_entry_orphan_error(
    code: &str,
    message: &str,
    message_key: &str,
) -> CommandError {
    CommandError::new(code, message, false)
        .localized(message_key)
        .field("identity")
}

pub(super) fn semantic_edit_references_battle_entry_identity(
    edit: &SemanticEdit,
    identity: &BattlePresentationIdentity,
) -> bool {
    match &edit.target {
        SemanticEditTarget::BattleEntryAtlases { before, after } => {
            battle_entry_atlas_edit_affects_identity(before, after, identity)
        }
        SemanticEditTarget::BattlePresentation { before, after } => {
            battle_presentation_edit_affects_identity(before, after, identity)
        }
        SemanticEditTarget::ScenarioLifecycle {
            identity: lifecycle_identity,
            related_battle_presentation,
            related_battle_entry_atlases,
            ..
        } if lifecycle_identity.mode == domain::CanonicalScenarioMode::Battle => {
            let presentation_affects = related_battle_presentation.as_ref().is_some_and(|related| {
                battle_presentation_edit_affects_identity(
                    &related.before.project,
                    &related.after.project,
                    identity,
                )
            });
            let atlas_affects = related_battle_entry_atlases.as_ref().is_some_and(|related| {
                battle_entry_atlas_edit_affects_identity(
                    &related.before.inspection,
                    &related.after.inspection,
                    identity,
                )
            });
            presentation_affects
                || atlas_affects
                || (related_battle_presentation.is_none()
                    && related_battle_entry_atlases.is_none())
        }
        _ => false,
    }
}

pub(super) fn semantic_edit_battle_entry_history_reference(
    edit: &SemanticEdit,
) -> BattleEntryHistoryReference {
    if matches!(
        &edit.target,
        SemanticEditTarget::ScenarioLifecycle {
            identity,
            related_battle_presentation: None,
            related_battle_entry_atlases: None,
            ..
        } if identity.mode == domain::CanonicalScenarioMode::Battle
    ) {
        return BattleEntryHistoryReference::All;
    }

    let mut candidates = BTreeSet::new();
    match &edit.target {
        SemanticEditTarget::BattleEntryAtlases { before, after } => {
            candidates.extend(
                before
                    .project
                    .sprites
                    .iter()
                    .chain(&after.project.sprites)
                    .map(|sprite| sprite.identity.clone()),
            );
        }
        SemanticEditTarget::BattlePresentation { before, after } => {
            candidates.extend(
                before
                    .battles
                    .iter()
                    .chain(&after.battles)
                    .map(|battle| {
                        BattlePresentationIdentity::new(battle.series.clone(), battle.level)
                    }),
            );
        }
        SemanticEditTarget::ScenarioLifecycle {
            identity,
            related_battle_presentation,
            related_battle_entry_atlases,
            ..
        } if identity.mode == domain::CanonicalScenarioMode::Battle => {
            if let Some(related) = related_battle_presentation {
                candidates.extend(
                    related
                        .before
                        .project
                        .battles
                        .iter()
                        .chain(&related.after.project.battles)
                        .map(|battle| {
                            BattlePresentationIdentity::new(battle.series.clone(), battle.level)
                        }),
                );
            }
            if let Some(related) = related_battle_entry_atlases {
                candidates.extend(
                    related
                        .before
                        .inspection
                        .project
                        .sprites
                        .iter()
                        .chain(&related.after.inspection.project.sprites)
                        .map(|sprite| sprite.identity.clone()),
                );
            }
        }
        _ => {}
    }
    candidates.retain(|identity| {
        semantic_edit_references_battle_entry_identity(edit, identity)
    });
    BattleEntryHistoryReference::from_identities(candidates)
}

pub(super) fn battle_entry_atlas_edit_affects_identity(
    before: &adapters::BattleEntryAtlasInspection,
    after: &adapters::BattleEntryAtlasInspection,
    identity: &BattlePresentationIdentity,
) -> bool {
    let before = before
        .project
        .sprites
        .iter()
        .filter(|sprite| sprite.identity == *identity)
        .collect::<Vec<_>>();
    let after = after
        .project
        .sprites
        .iter()
        .filter(|sprite| sprite.identity == *identity)
        .collect::<Vec<_>>();
    before != after
}

pub(super) fn battle_presentation_edit_affects_identity(
    before: &CanonicalBattlePresentationProject,
    after: &CanonicalBattlePresentationProject,
    identity: &BattlePresentationIdentity,
) -> bool {
    let before = before
        .battles
        .iter()
        .filter(|battle| {
            battle.series == identity.series && battle.level == identity.level
        })
        .collect::<Vec<_>>();
    let after = after
        .battles
        .iter()
        .filter(|battle| {
            battle.series == identity.series && battle.level == identity.level
        })
        .collect::<Vec<_>>();
    before != after
}
