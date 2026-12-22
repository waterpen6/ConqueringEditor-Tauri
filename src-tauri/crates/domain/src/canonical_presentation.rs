use serde::{Deserialize, Serialize};

use crate::{CanonicalPoint, CanonicalRect};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalMapPresentation {
    pub label_groups: Vec<CanonicalObjectGroup>,
    pub annotation_groups: Vec<CanonicalObjectGroup>,
    pub layers: CanonicalLayerState,
    pub style: CanonicalMapStyle,
    pub visual_layers: Vec<CanonicalVisualLayer>,
    pub background: Option<CanonicalAssetReference>,
    pub source_mask: Option<CanonicalAssetReference>,
    pub source_color_grid: Option<CanonicalAssetReference>,
    pub image_import: Option<CanonicalImageImportRecipe>,
    pub area_texture: Option<CanonicalAssetReference>,
    pub ocean_texture: Option<CanonicalAssetReference>,
    pub texture_library: Vec<CanonicalTextureLibraryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MapPresentationUpdate {
    pub import_id: String,
    pub map_id: u32,
    pub presentation: CanonicalMapPresentation,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalObjectGroup {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalLayerState {
    pub background: bool,
    pub terrain: bool,
    pub borders: bool,
    pub annotations: bool,
    pub labels: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalLineStyle {
    Solid,
    Dashed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalMapStyle {
    pub ocean_color: String,
    pub land_color: String,
    pub border_color: String,
    pub border_width: f64,
    pub border_line_style: CanonicalLineStyle,
    pub internal_dash_length: f64,
    pub internal_dash_gap: f64,
    pub sea_border_color: String,
    pub sea_border_width: f64,
    pub sea_border_line_style: CanonicalLineStyle,
    pub sea_internal_dash_length: f64,
    pub sea_internal_dash_gap: f64,
    pub coast_color: String,
    pub coast_width: f64,
    pub coast_line_style: CanonicalLineStyle,
    pub coast_glow_enabled: bool,
    pub coast_glow_color: String,
    pub coast_glow_width: f64,
    pub coast_glow_opacity: f64,
    pub coast_shadow_enabled: bool,
    pub coast_shadow_color: String,
    pub coast_shadow_width: f64,
    pub coast_shadow_opacity: f64,
    pub land_texture_opacity: f64,
    pub land_texture_scale: f64,
    pub land_texture_tint: String,
    pub land_texture_tint_strength: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_texture_follows_color: Option<bool>,
    pub ocean_texture_opacity: f64,
    pub ocean_texture_scale: f64,
    pub ocean_texture_tint: String,
    pub ocean_texture_tint_strength: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ocean_texture_follows_color: Option<bool>,
    pub selected_color: String,
    pub blocked_color: String,
    pub label_color: String,
    pub label_stroke_color: String,
    pub object_boundary_placement: CanonicalGlobalBoundaryPlacement,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalGlobalBoundaryPlacement {
    Above,
    Below,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAssetReference {
    pub name: String,
    pub mime_type: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_sampling: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MapPresentationAssetTarget {
    Background,
    SourceMask,
    SourceColorGrid,
    AreaTexture,
    OceanTexture,
    Texture { id: String },
    VisualLayer { id: String },
}

impl MapPresentationAssetTarget {
    pub fn resolve<'a>(
        &self,
        presentation: &'a CanonicalMapPresentation,
    ) -> Option<&'a CanonicalAssetReference> {
        match self {
            Self::Background => presentation.background.as_ref(),
            Self::SourceMask => presentation.source_mask.as_ref(),
            Self::SourceColorGrid => presentation.source_color_grid.as_ref(),
            Self::AreaTexture => presentation.area_texture.as_ref(),
            Self::OceanTexture => presentation.ocean_texture.as_ref(),
            Self::Texture { id } => presentation
                .texture_library
                .iter()
                .find(|entry| entry.id.as_str() == id.as_str())
                .map(|entry| &entry.asset),
            Self::VisualLayer { id } => presentation
                .visual_layers
                .iter()
                .find(|layer| layer.id.as_str() == id.as_str())
                .and_then(|layer| match &layer.content {
                    CanonicalVisualLayerContent::Image { asset } => Some(asset),
                    _ => None,
                }),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalTextureKind {
    Land,
    Sea,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalTextureLibraryEntry {
    pub id: String,
    pub kind: CanonicalTextureKind,
    pub enabled: bool,
    pub asset: CanonicalAssetReference,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CanonicalImageImportMode {
    Smart,
    Mask,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalImageImportRecipe {
    pub mode: CanonicalImageImportMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain_color_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict_source_regions: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict_subdivision: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict_min_region_pixels: Option<u32>,
    pub cluster_count: u32,
    pub min_component_cells: u32,
    pub color_tolerance: f64,
    pub transparent_threshold: u32,
    pub target_area_count: Option<u32>,
    pub land_area_count_ratio: Option<f64>,
    pub area_limit_merge_priority: Option<CanonicalTextureKind>,
    pub subdivide_areas: bool,
    pub reuse_existing_areas: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalVisualLayer {
    pub id: String,
    pub name: String,
    pub visible: bool,
    pub opacity: f64,
    pub content: CanonicalVisualLayerContent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum CanonicalVisualLayerContent {
    Map {
        vector_boundaries: Vec<CanonicalVectorBoundary>,
        vector_area_shapes: Vec<CanonicalVectorAreaShape>,
    },
    Image {
        asset: CanonicalAssetReference,
    },
    Linework {
        strokes: Vec<CanonicalLineworkStroke>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalVectorBoundary {
    pub id: String,
    pub area_a: i32,
    pub area_b: i32,
    pub points: Vec<CanonicalPoint>,
    pub bounds: CanonicalRect,
    pub closed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalVectorAreaShape {
    pub area_id: u32,
    pub loops: Vec<Vec<CanonicalPoint>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalLineworkStroke {
    pub id: String,
    pub points: Vec<CanonicalPoint>,
    pub bounds: CanonicalRect,
    pub closed: bool,
}
