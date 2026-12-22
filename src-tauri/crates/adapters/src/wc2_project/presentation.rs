use super::*;

pub(super) fn parse_object_groups(value: Option<&Value>) -> Vec<CanonicalObjectGroup> {
    let mut ids = BTreeSet::new();
    let mut result = Vec::new();
    if let Some(groups) = value.and_then(Value::as_array) {
        for group in groups.iter().take(MAX_OBJECT_GROUPS) {
            let Some(group) = group.as_object() else {
                continue;
            };
            let id = compatible_string(group.get("id"), "", 100);
            if id.is_empty() || !ids.insert(id.clone()) {
                continue;
            }
            result.push(CanonicalObjectGroup {
                id,
                name: compatible_string(group.get("name"), "未命名组", MAX_NAME_LENGTH),
            });
        }
    }
    result
}

pub(super) fn parse_labels(
    value: Option<&Value>,
    group_ids: &BTreeSet<String>,
) -> Result<Vec<CanonicalLabel>, CommandError> {
    let Some(labels) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    labels
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let node = object(value, &format!("labels[{index}]"))?;
            let group_id = node
                .get("groupId")
                .and_then(Value::as_str)
                .map(|value| value.chars().take(100).collect::<String>())
                .filter(|value| group_ids.contains(value));
            Ok(CanonicalLabel {
                id: compatible_string(node.get("id"), &format!("label-{index}"), 100),
                text: compatible_string(node.get("text"), "", MAX_LABEL_LENGTH),
                group_id,
                boundary_placement: parse_boundary_placement(node.get("boundaryPlacement")),
                position: parse_point(node.get("position"), CanonicalPoint { x: 0.0, y: 0.0 }),
                font_family: compatible_string(
                    node.get("fontFamily"),
                    "Georgia, 'Times New Roman', 'Noto Serif SC', serif",
                    200,
                ),
                font_size: bounded(node.get("fontSize"), 28.0, 8.0, 160.0),
                color: canonical_color(node.get("color"), "#f4edda"),
                stroke_color: canonical_color(node.get("strokeColor"), "#34342d"),
                stroke_width: bounded(node.get("strokeWidth"), 3.0, 0.0, 20.0),
                align: match node.get("align").and_then(Value::as_str) {
                    Some("left") => CanonicalTextAlign::Left,
                    Some("right") => CanonicalTextAlign::Right,
                    _ => CanonicalTextAlign::Center,
                },
                rotation: bounded(node.get("rotation"), 0.0, -180.0, 180.0),
                scale_x: compatible_f64(node.get("scaleX"), 1.0).max(MIN_OBJECT_SCALE),
                scale_y: compatible_f64(node.get("scaleY"), 1.0).max(MIN_OBJECT_SCALE),
                skew_x: bounded(node.get("skewX"), 0.0, -60.0, 60.0),
                skew_y: bounded(node.get("skewY"), 0.0, -60.0, 60.0),
                bend: bounded(node.get("bend"), 0.0, -1.0, 1.0),
                opacity: bounded(node.get("opacity"), 1.0, 0.0, 1.0),
                visible: node.get("visible").and_then(Value::as_bool) != Some(false),
            })
        })
        .collect()
}

pub(super) fn parse_annotation_assets(
    value: Option<&Value>,
) -> Result<Vec<CanonicalAnnotationAsset>, CommandError> {
    let Some(assets) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut ids = BTreeSet::new();
    assets
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let node = object(value, &format!("annotationAssets[{index}]"))?;
            let id = compatible_string(node.get("id"), &format!("annotation-asset-{index}"), 100);
            if !ids.insert(id.clone()) {
                return Err(invalid_schema(format!("标注资源 ID {id} 重复")));
            }
            Ok(CanonicalAnnotationAsset {
                id,
                name: compatible_string(node.get("name"), "asset", MAX_NAME_LENGTH),
                mime_type: normalize_mime(node.get("mimeType").and_then(Value::as_str))?,
                width: compatible_integer(node.get("width"), 32, 1, 4_096),
                height: compatible_integer(node.get("height"), 32, 1, 4_096),
                file: node
                    .get("file")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid_schema("标注资源缺少 file"))?
                    .to_owned(),
            })
        })
        .collect()
}

pub(super) fn parse_annotations(
    value: Option<&Value>,
    group_ids: &BTreeSet<String>,
    asset_ids: &BTreeSet<&str>,
) -> Result<Vec<CanonicalAnnotation>, CommandError> {
    let Some(annotations) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    annotations
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let node = object(value, &format!("annotations[{index}]"))?;
            let asset_id = compatible_string(node.get("assetId"), "", 100);
            if !asset_ids.contains(asset_id.as_str()) {
                return Err(invalid_schema(format!(
                    "标注 {} 引用了不存在的资源 {asset_id}",
                    index + 1
                )));
            }
            let group_id = node
                .get("groupId")
                .and_then(Value::as_str)
                .map(|value| value.chars().take(100).collect::<String>())
                .filter(|value| group_ids.contains(value));
            Ok(CanonicalAnnotation {
                id: compatible_string(node.get("id"), &format!("annotation-{index}"), 100),
                asset_id,
                name: compatible_string(
                    node.get("name"),
                    &format!("标注 {}", index + 1),
                    MAX_NAME_LENGTH,
                ),
                group_id,
                boundary_placement: parse_boundary_placement(node.get("boundaryPlacement")),
                position: parse_point(node.get("position"), CanonicalPoint { x: 0.0, y: 0.0 }),
                size: bounded(node.get("size"), 32.0, 8.0, 256.0),
                rotation: bounded(node.get("rotation"), 0.0, -180.0, 180.0),
                scale_x: compatible_f64(node.get("scaleX"), 1.0).max(MIN_OBJECT_SCALE),
                scale_y: compatible_f64(node.get("scaleY"), 1.0).max(MIN_OBJECT_SCALE),
                skew_x: bounded(node.get("skewX"), 0.0, -60.0, 60.0),
                skew_y: bounded(node.get("skewY"), 0.0, -60.0, 60.0),
                bend: bounded(node.get("bend"), 0.0, -1.0, 1.0),
                opacity: bounded(node.get("opacity"), 1.0, 0.0, 1.0),
                visible: node.get("visible").and_then(Value::as_bool) != Some(false),
            })
        })
        .collect()
}

pub(super) fn parse_map_presentation(
    root: &Path,
    map: &Map<String, Value>,
    label_groups: Vec<CanonicalObjectGroup>,
    annotation_groups: Vec<CanonicalObjectGroup>,
) -> Result<CanonicalMapPresentation, CommandError> {
    let map_id = map.get("mapId").and_then(Value::as_u64).unwrap_or_default();
    let background = parse_asset_reference(map.get("background"), "background")?;
    let source_mask = parse_asset_reference(map.get("sourceMask"), "sourceMask")?;
    let source_color_grid = parse_asset_reference(map.get("sourceColorGrid"), "sourceColorGrid")?;
    let area_texture = parse_asset_reference(map.get("areaTexture"), "areaTexture")?;
    let ocean_texture = parse_asset_reference(map.get("oceanTexture"), "oceanTexture")?;
    let map_uid = compatible_string(map.get("uid"), &format!("map-{map_id}"), 100);
    let visual_layers =
        parse_visual_layers(map.get("visualLayers"), &map_uid, background.as_ref(),
            &mut geometry_storage::GeometryReader::new(root, map)?)?;
    let effective_background = background.or_else(|| {
        visual_layers.iter().find_map(|layer| match &layer.content {
            CanonicalVisualLayerContent::Image { asset } => Some(asset.clone()),
            _ => None,
        })
    });
    Ok(CanonicalMapPresentation {
        label_groups,
        annotation_groups,
        layers: parse_layer_state(map.get("layers")),
        style: parse_map_style(map.get("style"))?,
        visual_layers,
        background: effective_background,
        source_mask,
        source_color_grid,
        image_import: parse_image_import_recipe(map.get("imageImport"))?,
        area_texture,
        ocean_texture,
        texture_library: parse_texture_library(map.get("textureLibrary"))?,
    })
}

pub(super) fn parse_layer_state(value: Option<&Value>) -> CanonicalLayerState {
    let node = value.and_then(Value::as_object);
    let annotations = match node.and_then(|node| node.get("annotations")) {
        Some(value) => value.as_bool() != Some(false),
        None => {
            node.and_then(|node| node.get("buildings"))
                .and_then(Value::as_bool)
                != Some(false)
        }
    };
    CanonicalLayerState {
        background: node
            .and_then(|node| node.get("background"))
            .and_then(Value::as_bool)
            != Some(false),
        terrain: node
            .and_then(|node| node.get("terrain"))
            .and_then(Value::as_bool)
            != Some(false),
        borders: node
            .and_then(|node| node.get("borders"))
            .and_then(Value::as_bool)
            != Some(false),
        annotations,
        labels: node
            .and_then(|node| node.get("labels"))
            .and_then(Value::as_bool)
            != Some(false),
    }
}

pub(super) fn parse_map_style(value: Option<&Value>) -> Result<CanonicalMapStyle, CommandError> {
    let node = value.and_then(Value::as_object);
    let follows_color = |key: &str| node.and_then(|node| node.get(key)).map(|value| {
        value.as_bool().ok_or_else(|| invalid_schema(format!("style.{key} 必须是布尔值")))
    }).transpose();
    let border_color = style_color(node, "borderColor", "#6b6255");
    let border_width = style_number(node, "borderWidth", 0.9, 0.1, 20.0);
    let border_line_style = style_line(node, "borderLineStyle", CanonicalLineStyle::Dashed);
    let internal_dash_length = style_number(node, "internalDashLength", 7.0, 1.0, 40.0);
    let internal_dash_gap = style_number(node, "internalDashGap", 5.0, 1.0, 40.0);
    let legacy_texture_opacity = style_number(node, "textureOpacity", 0.42, 0.0, 1.0);
    let legacy_texture_scale = style_number(node, "textureScale", 0.62, 0.1, 4.0);
    Ok(CanonicalMapStyle {
        ocean_color: style_color(node, "oceanColor", "#343c58"),
        land_color: style_color(node, "landColor", "#cdbd9e"),
        border_color: border_color.clone(),
        border_width,
        border_line_style,
        internal_dash_length,
        internal_dash_gap,
        sea_border_color: style_color(node, "seaBorderColor", &border_color),
        sea_border_width: style_number(node, "seaBorderWidth", border_width, 0.1, 20.0),
        sea_border_line_style: style_line(node, "seaBorderLineStyle", border_line_style),
        sea_internal_dash_length: style_number(
            node,
            "seaInternalDashLength",
            internal_dash_length,
            1.0,
            40.0,
        ),
        sea_internal_dash_gap: style_number(
            node,
            "seaInternalDashGap",
            internal_dash_gap,
            1.0,
            40.0,
        ),
        coast_color: style_color(node, "coastColor", "#40382d"),
        coast_width: style_number(node, "coastWidth", 2.25, 0.1, 40.0),
        coast_line_style: style_line(node, "coastLineStyle", CanonicalLineStyle::Solid),
        coast_glow_enabled: style_bool(node, "coastGlowEnabled", true),
        coast_glow_color: style_color(node, "coastGlowColor", "#7dbebe"),
        coast_glow_width: style_number(node, "coastGlowWidth", 8.0, 0.0, 80.0),
        coast_glow_opacity: style_number(node, "coastGlowOpacity", 0.3, 0.0, 1.0),
        coast_shadow_enabled: style_bool(node, "coastShadowEnabled", true),
        coast_shadow_color: style_color(node, "coastShadowColor", "#131f2b"),
        coast_shadow_width: style_number(node, "coastShadowWidth", 14.0, 0.0, 80.0),
        coast_shadow_opacity: style_number(node, "coastShadowOpacity", 0.3, 0.0, 1.0),
        land_texture_opacity: style_number(
            node,
            "landTextureOpacity",
            legacy_texture_opacity,
            0.0,
            1.0,
        ),
        land_texture_scale: style_number(node, "landTextureScale", legacy_texture_scale, 0.1, 4.0),
        land_texture_tint: style_color(node, "landTextureTint", "#cdbd9e"),
        land_texture_tint_strength: style_number(node, "landTextureTintStrength", 0.0, 0.0, 1.0),
        land_texture_follows_color: follows_color("landTextureFollowsColor")?,
        ocean_texture_opacity: style_number(node, "oceanTextureOpacity", 1.0, 0.0, 1.0),
        ocean_texture_scale: style_number(
            node,
            "oceanTextureScale",
            legacy_texture_scale,
            0.1,
            4.0,
        ),
        ocean_texture_tint: style_color(node, "oceanTextureTint", "#343c58"),
        ocean_texture_tint_strength: style_number(node, "oceanTextureTintStrength", 0.0, 0.0, 1.0),
        ocean_texture_follows_color: follows_color("oceanTextureFollowsColor")?,
        selected_color: style_color(node, "selectedColor", "#e3a04a"),
        blocked_color: style_color(node, "blockedColor", "#b74632"),
        label_color: style_color(node, "labelColor", "#d8cbb3"),
        label_stroke_color: style_color(node, "labelStrokeColor", "#343443"),
        object_boundary_placement: if node
            .and_then(|node| node.get("objectBoundaryPlacement"))
            .and_then(Value::as_str)
            == Some("below")
        {
            CanonicalGlobalBoundaryPlacement::Below
        } else {
            CanonicalGlobalBoundaryPlacement::Above
        },
    })
}

pub(super) fn style_color(node: Option<&Map<String, Value>>, key: &str, fallback: &str) -> String {
    node.and_then(|node| node.get(key))
        .and_then(Value::as_str)
        .filter(|value| {
            value.len() == 7
                && value.starts_with('#')
                && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .unwrap_or(fallback)
        .to_owned()
}

pub(super) fn style_number(
    node: Option<&Map<String, Value>>,
    key: &str,
    fallback: f64,
    minimum: f64,
    maximum: f64,
) -> f64 {
    bounded(
        node.and_then(|node| node.get(key)),
        fallback,
        minimum,
        maximum,
    )
}

pub(super) fn style_bool(node: Option<&Map<String, Value>>, key: &str, fallback: bool) -> bool {
    node.and_then(|node| node.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(fallback)
}

pub(super) fn style_line(
    node: Option<&Map<String, Value>>,
    key: &str,
    fallback: CanonicalLineStyle,
) -> CanonicalLineStyle {
    match node.and_then(|node| node.get(key)).and_then(Value::as_str) {
        Some("solid") => CanonicalLineStyle::Solid,
        Some("dashed") => CanonicalLineStyle::Dashed,
        _ => fallback,
    }
}

pub(super) fn parse_asset_reference(
    value: Option<&Value>,
    label: &str,
) -> Result<Option<CanonicalAssetReference>, CommandError> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let node = object(value, label)?;
    let file = node
        .get("file")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_schema(format!("{label} 缺少 file")))?
        .to_owned();
    validate_archive_path(&file)?;
    Ok(Some(CanonicalAssetReference {
        name: compatible_string(node.get("name"), "asset", MAX_NAME_LENGTH),
        mime_type: normalize_mime(node.get("mimeType").and_then(Value::as_str))?,
        file,
        texture_sampling: match node.get("textureSampling") {
            None => None,
            Some(Value::String(value)) if value == "stretch" || value == "source" || value == "features" => Some(value.clone()),
            Some(_) => return Err(invalid_schema("资源 textureSampling 必须为 stretch、source 或 features")),
        },
    }))
}

pub(super) fn parse_texture_library(
    value: Option<&Value>,
) -> Result<Vec<CanonicalTextureLibraryEntry>, CommandError> {
    let Some(entries) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for (index, value) in entries.iter().enumerate() {
        let node = match value.as_object() {
            Some(node) => node,
            None => continue,
        };
        let Some(asset) = parse_asset_reference(Some(value), &format!("textureLibrary[{index}]"))?
        else {
            continue;
        };
        result.push(CanonicalTextureLibraryEntry {
            id: compatible_string(
                node.get("id"),
                &format!("texture-{}", result.len() + 1),
                100,
            ),
            kind: if node.get("kind").and_then(Value::as_str) == Some("sea") {
                CanonicalTextureKind::Sea
            } else {
                CanonicalTextureKind::Land
            },
            enabled: node.get("enabled").and_then(Value::as_bool) != Some(false),
            asset,
        });
    }
    Ok(result)
}

pub(super) fn parse_image_import_recipe(
    value: Option<&Value>,
) -> Result<Option<CanonicalImageImportRecipe>, CommandError> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let node = object(value, "imageImport")?;
    let terrain_color_mode = node.get("terrainColorMode").map(|value| {
        value.as_str().filter(|mode| matches!(*mode, "auto" | "light-land" | "dark-land"))
            .map(str::to_owned).ok_or_else(|| invalid_schema("图片海陆配色选项无效"))
    }).transpose()?;
    let strict_source_regions = node.get("strictSourceRegions").map(|value| {
        value.as_bool().ok_or_else(|| invalid_schema("强制跟随底图选项必须是布尔值"))
    }).transpose()?;
    let strict_min_region_pixels = node.get("strictMinRegionPixels").map(|value| {
        value.as_u64().filter(|pixels| *pixels <= 1_000_000_000).map(|pixels| pixels as u32)
            .ok_or_else(|| invalid_schema("极小地块阈值必须是 0..=1000000000 的整数"))
    }).transpose()?;
    let target_area_count = node.get("targetAreaCount").and_then(|value| {
        let value = value.as_f64()?;
        (value.is_finite() && value.fract() == 0.0)
            .then(|| value.clamp(1.0, f64::from(MAX_NATIVE_AREA_COUNT)) as u32)
    });
    let land_area_count_ratio = node
        .get("landAreaCountRatio")
        .or_else(|| node.get("landRatio"))
        .map(|value| bounded(Some(value), 50.0, 1.0, 99.0));
    let area_limit_merge_priority = match node.get("areaLimitMergePriority").and_then(Value::as_str)
    {
        Some("land") => Some(CanonicalTextureKind::Land),
        Some("sea") => Some(CanonicalTextureKind::Sea),
        _ => None,
    };
    Ok(Some(CanonicalImageImportRecipe {
        mode: if node.get("mode").and_then(Value::as_str) == Some("mask") {
            CanonicalImageImportMode::Mask
        } else {
            CanonicalImageImportMode::Smart
        },
        cluster_count: rounded_integer(node.get("clusterCount"), 24.0, 2, 64),
        terrain_color_mode,
        strict_source_regions,
        strict_subdivision: node.get("strictSubdivision").map(|value| value.as_bool()
            .ok_or_else(|| invalid_schema("强制跟随细分选项必须是布尔值"))).transpose()?,
        strict_min_region_pixels,
        min_component_cells: rounded_integer(node.get("minComponentCells"), 2.0, 1, 1_000_000),
        color_tolerance: bounded(node.get("colorTolerance"), 18.0, 0.0, 255.0),
        transparent_threshold: rounded_integer(node.get("transparentThreshold"), 24.0, 0, 255),
        target_area_count,
        land_area_count_ratio,
        area_limit_merge_priority,
        subdivide_areas: node.get("subdivideAreas").and_then(Value::as_bool) != Some(false),
        reuse_existing_areas: node.get("reuseExistingAreas").and_then(Value::as_bool)
            != Some(false),
    }))
}

pub(super) fn rounded_integer(value: Option<&Value>, fallback: f64, minimum: u32, maximum: u32) -> u32 {
    compatible_f64(value, fallback)
        .round()
        .clamp(f64::from(minimum), f64::from(maximum)) as u32
}

#[cfg(test)]
mod recognition_parameter_tests {
    use super::*;

    #[test]
    fn image_recipe_keeps_expanded_limits_and_legacy_defaults() {
        let expanded = serde_json::json!({"mode":"smart","strictSourceRegions":true,
            "strictMinRegionPixels":1_000_000_000,"minComponentCells":1_000_000,"colorTolerance":255});
        let recipe = parse_image_import_recipe(Some(&expanded)).unwrap().unwrap();
        assert_eq!(recipe.strict_min_region_pixels, Some(1_000_000_000));
        assert_eq!(recipe.min_component_cells, 1_000_000);
        assert_eq!(recipe.color_tolerance, 255.0);
        let legacy = serde_json::json!({"mode":"smart","strictMinRegionPixels":64});
        let recipe = parse_image_import_recipe(Some(&legacy)).unwrap().unwrap();
        assert_eq!(recipe.strict_min_region_pixels, Some(64));
        assert_eq!(recipe.min_component_cells, 2);
        assert_eq!(recipe.color_tolerance, 18.0);
        for minimum in [-1_i64, 1_000_000_001] {
            assert!(parse_image_import_recipe(Some(&serde_json::json!({"strictMinRegionPixels":minimum}))).is_err());
        }
    }
}

pub(super) fn parse_visual_layers(
    value: Option<&Value>,
    map_uid: &str,
    background: Option<&CanonicalAssetReference>,
    geometry: &mut geometry_storage::GeometryReader<'_>,
) -> Result<Vec<CanonicalVisualLayer>, CommandError> {
    let values = value
        .and_then(Value::as_array)
        .map(|values| &values[..values.len().min(128)])
        .unwrap_or_default();
    let mut result = Vec::new();
    let mut has_map_layer = false;
    for (index, value) in values.iter().enumerate() {
        let node = object(value, &format!("visualLayers[{index}]"))?;
        let id = compatible_string(node.get("id"), &format!("layer-{index}"), 100);
        let name = compatible_string(node.get("name"), "未命名图层", MAX_NAME_LENGTH);
        let visible = node.get("visible").and_then(Value::as_bool) != Some(false);
        let opacity = bounded(node.get("opacity"), 1.0, 0.0, 1.0);
        let content = match node.get("kind").and_then(Value::as_str) {
            Some("map") if !has_map_layer => {
                has_map_layer = true;
                CanonicalVisualLayerContent::Map {
                    vector_boundaries: parse_vector_boundaries(node.get("vectorBoundaries"), geometry)?,
                    vector_area_shapes: parse_vector_area_shapes(node.get("vectorAreaShapes"), geometry)?,
                }
            }
            Some("image") => {
                let Some(asset) = parse_asset_reference(
                    node.get("asset"),
                    &format!("visualLayers[{index}].asset"),
                )?
                else {
                    continue;
                };
                CanonicalVisualLayerContent::Image { asset }
            }
            Some("linework") => CanonicalVisualLayerContent::Linework {
                strokes: parse_linework_strokes(node.get("strokes"), geometry)?,
            },
            _ => continue,
        };
        result.push(CanonicalVisualLayer {
            id,
            name,
            visible,
            opacity,
            content,
        });
    }
    if !has_map_layer {
        result.push(CanonicalVisualLayer {
            id: format!("{map_uid}-content"),
            name: "地图数据".into(),
            visible: true,
            opacity: 1.0,
            content: CanonicalVisualLayerContent::Map {
                vector_boundaries: Vec::new(),
                vector_area_shapes: Vec::new(),
            },
        });
    }
    if !result
        .iter()
        .any(|layer| matches!(layer.content, CanonicalVisualLayerContent::Image { .. }))
    {
        if let Some(background) = background {
            result.insert(
                0,
                CanonicalVisualLayer {
                    id: format!("{map_uid}-source"),
                    name: background.name.clone(),
                    visible: true,
                    opacity: 1.0,
                    content: CanonicalVisualLayerContent::Image {
                        asset: background.clone(),
                    },
                },
            );
        }
    }
    Ok(result)
}

pub(super) fn parse_vector_boundaries(
    value: Option<&Value>,
    geometry: &mut geometry_storage::GeometryReader<'_>,
) -> Result<Vec<CanonicalVectorBoundary>, CommandError> {
    let Some(values) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let node = object(value, &format!("vectorBoundaries[{index}]"))?;
        let points = geometry.points(node.get("points"), 2)?;
        if points.len() < 2 {
            continue;
        }
        result.push(CanonicalVectorBoundary {
            id: compatible_string(node.get("id"), &format!("boundary-{index}"), 100),
            area_a: required_i32(
                node.get("areaA"),
                &format!("vectorBoundaries[{index}].areaA"),
            )?
            .clamp(-1, MAX_AREA_ID as i32),
            area_b: required_i32(
                node.get("areaB"),
                &format!("vectorBoundaries[{index}].areaB"),
            )?
            .clamp(-1, MAX_AREA_ID as i32),
            bounds: vector_bounds(&points),
            points,
            closed: node.get("closed").and_then(Value::as_bool) == Some(true),
        });
    }
    Ok(result)
}

pub(super) fn parse_vector_area_shapes(
    value: Option<&Value>,
    geometry: &mut geometry_storage::GeometryReader<'_>,
) -> Result<Vec<CanonicalVectorAreaShape>, CommandError> {
    let Some(values) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let node = object(value, &format!("vectorAreaShapes[{index}]"))?;
        let loops = node
            .get("loops")
            .and_then(Value::as_array)
            .map(|loops| {
                loops
                    .iter()
                    .map(|value| geometry.points(Some(value), 3))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?.unwrap_or_default().into_iter().filter(|points| points.len() >= 3).collect::<Vec<_>>();
        if loops.is_empty() {
            continue;
        }
        result.push(CanonicalVectorAreaShape {
            area_id: required_u32(
                node.get("areaId"),
                &format!("vectorAreaShapes[{index}].areaId"),
            )?
            .min(MAX_AREA_ID),
            loops,
        });
    }
    Ok(result)
}

pub(super) fn parse_linework_strokes(
    value: Option<&Value>,
    geometry: &mut geometry_storage::GeometryReader<'_>,
) -> Result<Vec<CanonicalLineworkStroke>, CommandError> {
    let Some(values) = value.and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut result = Vec::new();
    for (index, value) in values.iter().take(5_000).enumerate() {
        let node = object(value, &format!("lineworkStrokes[{index}]"))?;
        let points = geometry.points(node.get("points"), 2)?;
        if points.len() < 2 {
            continue;
        }
        result.push(CanonicalLineworkStroke {
            id: compatible_string(node.get("id"), &format!("stroke-{index}"), 100),
            bounds: vector_bounds(&points),
            points,
            closed: node.get("closed").and_then(Value::as_bool) == Some(true),
        });
    }
    Ok(result)
}

pub(super) fn parse_vector_points(value: Option<&Value>, minimum: usize) -> Vec<CanonicalPoint> {
    let points = value
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .map(|value| parse_point(Some(value), CanonicalPoint { x: 0.0, y: 0.0 }))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if points.len() >= minimum {
        points
    } else {
        Vec::new()
    }
}

pub(super) fn vector_bounds(points: &[CanonicalPoint]) -> CanonicalRect {
    let Some(first) = points.first() else {
        return CanonicalRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        };
    };
    let (mut minimum_x, mut minimum_y, mut maximum_x, mut maximum_y) =
        (first.x, first.y, first.x, first.y);
    for point in &points[1..] {
        minimum_x = minimum_x.min(point.x);
        minimum_y = minimum_y.min(point.y);
        maximum_x = maximum_x.max(point.x);
        maximum_y = maximum_y.max(point.y);
    }
    CanonicalRect {
        x: minimum_x,
        y: minimum_y,
        width: maximum_x - minimum_x,
        height: maximum_y - minimum_y,
    }
}

pub(super) fn required_i32(value: Option<&Value>, label: &str) -> Result<i32, CommandError> {
    value
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(|| invalid_schema(format!("{label} 必须是 i32 整数")))
}
