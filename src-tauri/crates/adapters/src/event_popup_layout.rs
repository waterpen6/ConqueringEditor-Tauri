use std::{collections::BTreeSet, fs, path::Path};

use domain::{
    CanonicalEventPopupLayout, CommandError, EventPopupChoiceFillMode, EventPopupChoiceStyle,
    EventPopupConfirmMode, EventPopupConfirmStyle, EventPopupElementAssets, EventPopupLayouts,
    EventPopupModeLayout, EventPopupRegion, EventPopupStyle,
};
use serde::{Deserialize, Serialize};

use crate::event_asset_path;

pub const EVENT_POPUP_LAYOUT_PATH: &str = "event_popup/layout.json";
pub const EVENT_POPUP_BOARD_WIDTH: u16 = 960;
pub const EVENT_POPUP_BOARD_HEIGHT: u16 = 640;

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawConfig {
    V3(Box<RawV3>),
    V2(Box<RawV2>),
    V1(RawV1),
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawV3 {
    version: u8,
    width: u16,
    height: u16,
    id: String,
    name: String,
    background: String,
    element_assets: RawElementAssets,
    layouts: RawLayouts,
    choice_style: RawChoiceStyle,
    confirm_style: RawConfirmStyle,
    styles: Vec<RawStyle>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawStyle {
    id: String,
    name: String,
    background: String,
    element_assets: RawElementAssets,
    layouts: RawLayouts,
    choice_style: RawChoiceStyle,
    confirm_style: RawConfirmStyle,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawElementAssets {
    image: String,
    title: String,
    body: String,
    effect: String,
    choices: String,
    confirm: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawV2 {
    version: u8,
    width: u16,
    height: u16,
    background: String,
    layouts: RawLayouts,
    choice_style: RawChoiceStyle,
    confirm_style: RawConfirmStyle,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawV1 {
    version: u8,
    width: u16,
    height: u16,
    background: String,
    image: RawRegion,
    title: RawRegion,
    body: RawRegion,
    effect: RawRegion,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawLayouts {
    with_image: RawModeLayout,
    without_image: RawModeLayout,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawModeLayout {
    image: RawRegion,
    title: RawRegion,
    body: RawRegion,
    effect: RawRegion,
    choices: RawRegion,
    confirm: RawRegion,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawRegion {
    x: u16,
    y: u16,
    width: u16,
    height: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    font_size: Option<u8>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawChoiceStyle {
    #[serde(default = "default_choice_fill_mode")]
    fill_mode: String,
    #[serde(default)]
    asset: String,
    background: String,
    selected_background: String,
    border: String,
    selected_border: String,
    text: String,
    selected_text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RawConfirmStyle {
    mode: String,
    asset: String,
    background: String,
    pressed_background: String,
    border: String,
    icon: String,
}

pub fn load_event_popup_layout(
    root: &Path,
) -> Result<Option<CanonicalEventPopupLayout>, CommandError> {
    let path = event_asset_path(root, EVENT_POPUP_LAYOUT_PATH)?;
    if !path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&path)
        .map_err(|error| invalid(format!("无法读取事件弹窗布局 {}：{error}", path.display())))?;
    parse_event_popup_layout(&bytes)
        .map(Some)
        .map_err(|error| error.field(EVENT_POPUP_LAYOUT_PATH))
}

pub fn parse_event_popup_layout(bytes: &[u8]) -> Result<CanonicalEventPopupLayout, CommandError> {
    let raw: RawConfig = serde_json::from_slice(bytes)
        .map_err(|error| invalid(format!("事件弹窗布局不是严格的 UTF-8 JSON：{error}")))?;
    let layout = match raw {
        RawConfig::V3(value) => canonical_from_v3(*value)?,
        RawConfig::V2(value) => canonical_from_v2(*value)?,
        RawConfig::V1(value) => migrate_v1(value)?,
    };
    validate_event_popup_layout(&layout)?;
    Ok(layout)
}

pub fn encode_event_popup_layout(
    layout: &CanonicalEventPopupLayout,
) -> Result<Vec<u8>, CommandError> {
    validate_event_popup_layout(layout)?;
    let raw = RawV3 {
        version: 3,
        width: EVENT_POPUP_BOARD_WIDTH,
        height: EVENT_POPUP_BOARD_HEIGHT,
        id: layout.id.clone(),
        name: layout.name.clone(),
        background: layout.background.clone(),
        element_assets: raw_element_assets(&layout.element_assets),
        layouts: raw_layouts(&layout.layouts),
        choice_style: raw_choice_style(&layout.choice_style),
        confirm_style: raw_confirm_style(&layout.confirm_style),
        styles: layout.styles.iter().map(raw_style).collect(),
    };
    let mut bytes = serde_json::to_vec_pretty(&raw)
        .map_err(|error| CommandError::internal(format!("无法编码事件弹窗布局：{error}")))?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn validate_event_popup_layout(layout: &CanonicalEventPopupLayout) -> Result<(), CommandError> {
    if layout
        .migrated_from
        .is_some_and(|version| !matches!(version, 1 | 2))
    {
        return Err(invalid("事件弹窗 migratedFrom 只能是 1、2 或 null"));
    }
    if layout.version != 3
        || layout.width != EVENT_POPUP_BOARD_WIDTH
        || layout.height != EVENT_POPUP_BOARD_HEIGHT
    {
        return Err(invalid("事件弹窗规范布局必须是 v3 和 960×640"));
    }
    if layout.id != "system" {
        return Err(invalid("事件弹窗根样式 ID 必须为 system"));
    }
    if layout.styles.len() > 128 {
        return Err(invalid("事件弹窗自定义样式最多允许 128 个"));
    }
    validate_style_fields(
        &layout.id,
        &layout.name,
        &layout.background,
        &layout.element_assets,
        &layout.layouts,
        &layout.choice_style,
        &layout.confirm_style,
        "system",
    )?;
    let mut ids = BTreeSet::from([layout.id.as_str()]);
    for (index, style) in layout.styles.iter().enumerate() {
        if !ids.insert(style.id.as_str()) {
            return Err(invalid(format!("事件弹窗样式 ID {} 重复", style.id)));
        }
        validate_style_fields(
            &style.id,
            &style.name,
            &style.background,
            &style.element_assets,
            &style.layouts,
            &style.choice_style,
            &style.confirm_style,
            &format!("styles[{index}]"),
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn validate_style_fields(
    id: &str,
    name: &str,
    background: &str,
    element_assets: &EventPopupElementAssets,
    layouts: &EventPopupLayouts,
    choice_style: &EventPopupChoiceStyle,
    confirm_style: &EventPopupConfirmStyle,
    style_field: &str,
) -> Result<(), CommandError> {
    if !valid_style_id(id) {
        return Err(invalid(format!(
            "事件弹窗样式 {style_field}.id 必须是 1 到 64 位小写 kebab-case"
        )));
    }
    if name.trim().is_empty() || name.chars().count() > 80 {
        return Err(invalid(format!(
            "事件弹窗样式 {style_field}.name 必须是 1 到 80 个字符"
        )));
    }
    validate_popup_image_path(background, true, &format!("{style_field}.background"))?;
    for (name, path) in element_asset_entries(element_assets) {
        validate_popup_image_path(
            path,
            true,
            &format!("{style_field}.elementAssets.{name}"),
        )?;
    }
    validate_mode(
        &layouts.with_image,
        &format!("{style_field}.layouts.withImage"),
    )?;
    validate_mode(
        &layouts.without_image,
        &format!("{style_field}.layouts.withoutImage"),
    )?;
    match choice_style.fill_mode {
        EventPopupChoiceFillMode::Image => validate_popup_image_path(
            &choice_style.asset,
            false,
            &format!("{style_field}.choiceStyle.asset"),
        )?,
        EventPopupChoiceFillMode::Color => {
            if !choice_style.asset.is_empty() {
                return Err(invalid(format!(
                    "{style_field}.choiceStyle.asset 仅允许在 fillMode=image 时引用图片"
                )));
            }
        }
    }
    for (color_field, color) in [
        ("choiceStyle.background", &choice_style.background),
        (
            "choiceStyle.selectedBackground",
            &choice_style.selected_background,
        ),
        ("choiceStyle.border", &choice_style.border),
        (
            "choiceStyle.selectedBorder",
            &choice_style.selected_border,
        ),
        ("choiceStyle.text", &choice_style.text),
        (
            "choiceStyle.selectedText",
            &choice_style.selected_text,
        ),
        ("confirmStyle.background", &confirm_style.background),
        (
            "confirmStyle.pressedBackground",
            &confirm_style.pressed_background,
        ),
        ("confirmStyle.border", &confirm_style.border),
        ("confirmStyle.icon", &confirm_style.icon),
    ] {
        validate_color(color, &format!("{style_field}.{color_field}"))?;
    }
    match confirm_style.mode {
        EventPopupConfirmMode::Image => {
            validate_popup_image_path(
                &confirm_style.asset,
                false,
                &format!("{style_field}.confirmStyle.asset"),
            )?
        }
        EventPopupConfirmMode::Original | EventPopupConfirmMode::Custom => {
            if !confirm_style.asset.is_empty() {
                return Err(invalid(format!(
                    "{style_field}.confirmStyle.asset 仅允许在 mode=image 时引用图片"
                )));
            }
        }
    }
    Ok(())
}

pub fn default_event_popup_layout() -> CanonicalEventPopupLayout {
    CanonicalEventPopupLayout {
        version: 3,
        migrated_from: None,
        width: EVENT_POPUP_BOARD_WIDTH,
        height: EVENT_POPUP_BOARD_HEIGHT,
        id: "system".into(),
        name: "系统通用".into(),
        background: String::new(),
        element_assets: EventPopupElementAssets::default(),
        layouts: EventPopupLayouts {
            with_image: default_mode(true),
            without_image: default_mode(false),
        },
        choice_style: EventPopupChoiceStyle {
            fill_mode: EventPopupChoiceFillMode::Color,
            asset: String::new(),
            background: "#eee5cc".into(),
            selected_background: "#8f3f1b".into(),
            border: "#5b4831".into(),
            selected_border: "#8f3f1b".into(),
            text: "#362b1f".into(),
            selected_text: "#fff8e8".into(),
        },
        confirm_style: EventPopupConfirmStyle {
            mode: EventPopupConfirmMode::Original,
            asset: String::new(),
            background: "#8f3f1b".into(),
            pressed_background: "#6f2f1f".into(),
            border: "#efe5cc".into(),
            icon: "#ffffff".into(),
        },
        styles: Vec::new(),
    }
}

fn canonical_from_v3(value: RawV3) -> Result<CanonicalEventPopupLayout, CommandError> {
    if value.version != 3 {
        return Err(invalid("事件弹窗 v3 结构的 version 必须为 3"));
    }
    let root = canonical_style(
        RawStyle {
            id: value.id,
            name: value.name,
            background: value.background,
            element_assets: value.element_assets,
            layouts: value.layouts,
            choice_style: value.choice_style,
            confirm_style: value.confirm_style,
        },
        "system",
    )?;
    let styles = value
        .styles
        .into_iter()
        .enumerate()
        .map(|(index, style)| canonical_style(style, &format!("styles[{index}]")))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(CanonicalEventPopupLayout {
        version: 3,
        migrated_from: None,
        width: value.width,
        height: value.height,
        id: root.id,
        name: root.name,
        background: root.background,
        element_assets: root.element_assets,
        layouts: root.layouts,
        choice_style: root.choice_style,
        confirm_style: root.confirm_style,
        styles,
    })
}

fn canonical_from_v2(value: RawV2) -> Result<CanonicalEventPopupLayout, CommandError> {
    if value.version != 2 {
        return Err(invalid("事件弹窗 v2 结构的 version 必须为 2"));
    }
    let mut migrated = default_event_popup_layout();
    migrated.migrated_from = Some(2);
    migrated.width = value.width;
    migrated.height = value.height;
    migrated.background = normalize_popup_image_path(value.background, true, "background")?;
    migrated.layouts = EventPopupLayouts {
            with_image: canonical_mode(value.layouts.with_image, "layouts.withImage")?,
            without_image: canonical_mode(value.layouts.without_image, "layouts.withoutImage")?,
        };
    migrated.choice_style = EventPopupChoiceStyle {
            fill_mode: EventPopupChoiceFillMode::Color,
            asset: String::new(),
            background: normalize_color(value.choice_style.background, "choiceStyle.background")?,
            selected_background: normalize_color(
                value.choice_style.selected_background,
                "choiceStyle.selectedBackground",
            )?,
            border: normalize_color(value.choice_style.border, "choiceStyle.border")?,
            selected_border: normalize_color(
                value.choice_style.selected_border,
                "choiceStyle.selectedBorder",
            )?,
            text: normalize_color(value.choice_style.text, "choiceStyle.text")?,
            selected_text: normalize_color(
                value.choice_style.selected_text,
                "choiceStyle.selectedText",
            )?,
        };
    migrated.confirm_style = EventPopupConfirmStyle {
            mode: parse_confirm_mode(&value.confirm_style.mode)?,
            asset: normalize_popup_image_path(
                value.confirm_style.asset,
                true,
                "confirmStyle.asset",
            )?,
            background: normalize_color(value.confirm_style.background, "confirmStyle.background")?,
            pressed_background: normalize_color(
                value.confirm_style.pressed_background,
                "confirmStyle.pressedBackground",
            )?,
            border: normalize_color(value.confirm_style.border, "confirmStyle.border")?,
            icon: normalize_color(value.confirm_style.icon, "confirmStyle.icon")?,
        };
    Ok(migrated)
}

fn canonical_style(value: RawStyle, field: &str) -> Result<EventPopupStyle, CommandError> {
    Ok(EventPopupStyle {
        id: value.id,
        name: value.name.trim().to_owned(),
        background: normalize_popup_image_path(
            value.background,
            true,
            &format!("{field}.background"),
        )?,
        element_assets: canonical_element_assets(value.element_assets, field)?,
        layouts: EventPopupLayouts {
            with_image: canonical_mode(
                value.layouts.with_image,
                &format!("{field}.layouts.withImage"),
            )?,
            without_image: canonical_mode(
                value.layouts.without_image,
                &format!("{field}.layouts.withoutImage"),
            )?,
        },
        choice_style: canonical_choice_style(value.choice_style, field)?,
        confirm_style: canonical_confirm_style(value.confirm_style, field)?,
    })
}

fn canonical_element_assets(
    value: RawElementAssets,
    field: &str,
) -> Result<EventPopupElementAssets, CommandError> {
    Ok(EventPopupElementAssets {
        image: normalize_popup_image_path(
            value.image,
            true,
            &format!("{field}.elementAssets.image"),
        )?,
        title: normalize_popup_image_path(
            value.title,
            true,
            &format!("{field}.elementAssets.title"),
        )?,
        body: normalize_popup_image_path(
            value.body,
            true,
            &format!("{field}.elementAssets.body"),
        )?,
        effect: normalize_popup_image_path(
            value.effect,
            true,
            &format!("{field}.elementAssets.effect"),
        )?,
        choices: normalize_popup_image_path(
            value.choices,
            true,
            &format!("{field}.elementAssets.choices"),
        )?,
        confirm: normalize_popup_image_path(
            value.confirm,
            true,
            &format!("{field}.elementAssets.confirm"),
        )?,
    })
}

fn canonical_choice_style(
    value: RawChoiceStyle,
    field: &str,
) -> Result<EventPopupChoiceStyle, CommandError> {
    Ok(EventPopupChoiceStyle {
        fill_mode: parse_choice_fill_mode(&value.fill_mode)?,
        asset: normalize_popup_image_path(
            value.asset,
            true,
            &format!("{field}.choiceStyle.asset"),
        )?,
        background: normalize_color(
            value.background,
            &format!("{field}.choiceStyle.background"),
        )?,
        selected_background: normalize_color(
            value.selected_background,
            &format!("{field}.choiceStyle.selectedBackground"),
        )?,
        border: normalize_color(value.border, &format!("{field}.choiceStyle.border"))?,
        selected_border: normalize_color(
            value.selected_border,
            &format!("{field}.choiceStyle.selectedBorder"),
        )?,
        text: normalize_color(value.text, &format!("{field}.choiceStyle.text"))?,
        selected_text: normalize_color(
            value.selected_text,
            &format!("{field}.choiceStyle.selectedText"),
        )?,
    })
}

fn canonical_confirm_style(
    value: RawConfirmStyle,
    field: &str,
) -> Result<EventPopupConfirmStyle, CommandError> {
    Ok(EventPopupConfirmStyle {
        mode: parse_confirm_mode(&value.mode)?,
        asset: normalize_popup_image_path(
            value.asset,
            true,
            &format!("{field}.confirmStyle.asset"),
        )?,
        background: normalize_color(
            value.background,
            &format!("{field}.confirmStyle.background"),
        )?,
        pressed_background: normalize_color(
            value.pressed_background,
            &format!("{field}.confirmStyle.pressedBackground"),
        )?,
        border: normalize_color(value.border, &format!("{field}.confirmStyle.border"))?,
        icon: normalize_color(value.icon, &format!("{field}.confirmStyle.icon"))?,
    })
}

fn migrate_v1(value: RawV1) -> Result<CanonicalEventPopupLayout, CommandError> {
    if value.version != 1
        || value.width != EVENT_POPUP_BOARD_WIDTH
        || value.height != EVENT_POPUP_BOARD_HEIGHT
    {
        return Err(invalid("旧版事件弹窗布局必须是 v1 和 960×640"));
    }
    let image = canonical_region(value.image, false, "image")?;
    let title = canonical_region(value.title, true, "title")?;
    let body = canonical_region(value.body, true, "body")?;
    let effect = canonical_region(value.effect, true, "effect")?;
    let choices = default_mode(true).choices;
    let confirm_x = ((f64::from(body.x) + f64::from(body.width) * 0.5 - 67.5).round() as i32)
        .clamp(0, i32::from(EVENT_POPUP_BOARD_WIDTH - 40)) as u16;
    let legacy = EventPopupModeLayout {
        image,
        title,
        body,
        effect,
        choices,
        confirm: EventPopupRegion {
            x: confirm_x,
            y: 561,
            width: 135,
            height: 72,
            font_size: None,
        },
    };
    let mut migrated = default_event_popup_layout();
    migrated.migrated_from = Some(1);
    migrated.background = normalize_popup_image_path(value.background, true, "background")?;
    migrated.layouts = EventPopupLayouts {
        with_image: legacy.clone(),
        without_image: legacy,
    };
    Ok(migrated)
}

fn canonical_mode(value: RawModeLayout, field: &str) -> Result<EventPopupModeLayout, CommandError> {
    Ok(EventPopupModeLayout {
        image: canonical_region(value.image, false, &format!("{field}.image"))?,
        title: canonical_region(value.title, true, &format!("{field}.title"))?,
        body: canonical_region(value.body, true, &format!("{field}.body"))?,
        effect: canonical_region(value.effect, true, &format!("{field}.effect"))?,
        choices: canonical_region(value.choices, false, &format!("{field}.choices"))?,
        confirm: canonical_region(value.confirm, false, &format!("{field}.confirm"))?,
    })
}

fn canonical_region(
    value: RawRegion,
    with_font: bool,
    field: &str,
) -> Result<EventPopupRegion, CommandError> {
    let region = EventPopupRegion {
        x: value.x,
        y: value.y,
        width: value.width,
        height: value.height,
        font_size: value.font_size,
    };
    validate_region(&region, with_font, field)?;
    Ok(region)
}

fn validate_mode(value: &EventPopupModeLayout, field: &str) -> Result<(), CommandError> {
    validate_region(&value.image, false, &format!("{field}.image"))?;
    validate_region(&value.title, true, &format!("{field}.title"))?;
    validate_region(&value.body, true, &format!("{field}.body"))?;
    validate_region(&value.effect, true, &format!("{field}.effect"))?;
    validate_region(&value.choices, false, &format!("{field}.choices"))?;
    validate_region(&value.confirm, false, &format!("{field}.confirm"))
}

fn validate_region(
    value: &EventPopupRegion,
    with_font: bool,
    field: &str,
) -> Result<(), CommandError> {
    if value.x > EVENT_POPUP_BOARD_WIDTH - 40
        || value.y > EVENT_POPUP_BOARD_HEIGHT - 40
        || value.width < 40
        || value.height < 40
        || value
            .x
            .checked_add(value.width)
            .is_none_or(|right| right > EVENT_POPUP_BOARD_WIDTH)
        || value
            .y
            .checked_add(value.height)
            .is_none_or(|bottom| bottom > EVENT_POPUP_BOARD_HEIGHT)
    {
        return Err(invalid(format!(
            "事件弹窗区域 {field} 超出 960×640 画板或小于 40px"
        )));
    }
    match (with_font, value.font_size) {
        (true, Some(12..=64)) | (false, None) => Ok(()),
        (true, _) => Err(invalid(format!(
            "事件弹窗文本区域 {field} 的字号必须为 12..64"
        ))),
        (false, Some(_)) => Err(invalid(format!(
            "事件弹窗非文本区域 {field} 不允许 fontSize"
        ))),
    }
}

fn validate_color(value: &str, field: &str) -> Result<(), CommandError> {
    if value.len() != 7
        || !value.starts_with('#')
        || !value.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
        || value.bytes().any(|byte| byte.is_ascii_uppercase())
    {
        return Err(invalid(format!("事件弹窗颜色 {field} 必须是小写 #rrggbb")));
    }
    Ok(())
}

fn valid_style_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 || !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes.iter().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
        && !value.ends_with('-')
        && !value.contains("--")
}

fn element_asset_entries(
    assets: &EventPopupElementAssets,
) -> [(&'static str, &str); 6] {
    [
        ("image", assets.image.as_str()),
        ("title", assets.title.as_str()),
        ("body", assets.body.as_str()),
        ("effect", assets.effect.as_str()),
        ("choices", assets.choices.as_str()),
        ("confirm", assets.confirm.as_str()),
    ]
}

fn normalize_color(value: String, field: &str) -> Result<String, CommandError> {
    let normalized = value.to_ascii_lowercase();
    validate_color(&normalized, field)?;
    Ok(normalized)
}

fn validate_popup_image_path(
    value: &str,
    allow_empty: bool,
    field: &str,
) -> Result<(), CommandError> {
    if allow_empty && value.is_empty() {
        return Ok(());
    }
    let extension = value.rsplit_once('.').map(|(_, extension)| extension);
    if !value.starts_with("event_popup/")
        || value == EVENT_POPUP_LAYOUT_PATH
        || !matches!(extension, Some("png" | "jpg" | "jpeg" | "webp"))
        || value.contains("..")
        || value.contains('\\')
        || value.contains(':')
    {
        return Err(invalid(format!(
            "事件弹窗路径 {field} 必须引用 event_popup/ 下的安全图片"
        )));
    }
    Ok(())
}

fn normalize_popup_image_path(
    value: String,
    allow_empty: bool,
    field: &str,
) -> Result<String, CommandError> {
    validate_popup_image_path(&value, allow_empty, field)?;
    Ok(value)
}

fn parse_confirm_mode(value: &str) -> Result<EventPopupConfirmMode, CommandError> {
    match value {
        "original" => Ok(EventPopupConfirmMode::Original),
        "custom" => Ok(EventPopupConfirmMode::Custom),
        "image" => Ok(EventPopupConfirmMode::Image),
        _ => Err(invalid(
            "confirmStyle.mode 只能是 original、custom 或 image",
        )),
    }
}

fn default_choice_fill_mode() -> String {
    "color".into()
}

fn parse_choice_fill_mode(value: &str) -> Result<EventPopupChoiceFillMode, CommandError> {
    match value {
        "color" => Ok(EventPopupChoiceFillMode::Color),
        "image" => Ok(EventPopupChoiceFillMode::Image),
        _ => Err(invalid("choiceStyle.fillMode 只能是 color 或 image")),
    }
}

fn choice_fill_mode_name(value: EventPopupChoiceFillMode) -> &'static str {
    match value {
        EventPopupChoiceFillMode::Color => "color",
        EventPopupChoiceFillMode::Image => "image",
    }
}

fn confirm_mode_name(value: EventPopupConfirmMode) -> &'static str {
    match value {
        EventPopupConfirmMode::Original => "original",
        EventPopupConfirmMode::Custom => "custom",
        EventPopupConfirmMode::Image => "image",
    }
}

fn default_mode(with_image: bool) -> EventPopupModeLayout {
    let column = if with_image { (390, 458) } else { (96, 752) };
    EventPopupModeLayout {
        image: EventPopupRegion {
            x: 80,
            y: 88,
            width: 280,
            height: 427,
            font_size: None,
        },
        title: EventPopupRegion {
            x: column.0,
            y: 80,
            width: column.1,
            height: 64,
            font_size: Some(36),
        },
        body: EventPopupRegion {
            x: column.0,
            y: 153,
            width: column.1,
            height: 197,
            font_size: Some(25),
        },
        effect: EventPopupRegion {
            x: column.0,
            y: 379,
            width: column.1,
            height: 143,
            font_size: Some(25),
        },
        choices: EventPopupRegion {
            x: column.0,
            y: 260,
            width: column.1,
            height: 110,
            font_size: None,
        },
        confirm: EventPopupRegion {
            x: if with_image { 552 } else { 413 },
            y: 561,
            width: 135,
            height: 72,
            font_size: None,
        },
    }
}

fn raw_style(value: &EventPopupStyle) -> RawStyle {
    RawStyle {
        id: value.id.clone(),
        name: value.name.clone(),
        background: value.background.clone(),
        element_assets: raw_element_assets(&value.element_assets),
        layouts: raw_layouts(&value.layouts),
        choice_style: raw_choice_style(&value.choice_style),
        confirm_style: raw_confirm_style(&value.confirm_style),
    }
}

fn raw_element_assets(value: &EventPopupElementAssets) -> RawElementAssets {
    RawElementAssets {
        image: value.image.clone(),
        title: value.title.clone(),
        body: value.body.clone(),
        effect: value.effect.clone(),
        choices: value.choices.clone(),
        confirm: value.confirm.clone(),
    }
}

fn raw_layouts(value: &EventPopupLayouts) -> RawLayouts {
    RawLayouts {
        with_image: raw_mode(&value.with_image),
        without_image: raw_mode(&value.without_image),
    }
}

fn raw_choice_style(value: &EventPopupChoiceStyle) -> RawChoiceStyle {
    RawChoiceStyle {
        fill_mode: choice_fill_mode_name(value.fill_mode).into(),
        asset: value.asset.clone(),
        background: value.background.clone(),
        selected_background: value.selected_background.clone(),
        border: value.border.clone(),
        selected_border: value.selected_border.clone(),
        text: value.text.clone(),
        selected_text: value.selected_text.clone(),
    }
}

fn raw_confirm_style(value: &EventPopupConfirmStyle) -> RawConfirmStyle {
    RawConfirmStyle {
        mode: confirm_mode_name(value.mode).into(),
        asset: value.asset.clone(),
        background: value.background.clone(),
        pressed_background: value.pressed_background.clone(),
        border: value.border.clone(),
        icon: value.icon.clone(),
    }
}

fn raw_mode(value: &EventPopupModeLayout) -> RawModeLayout {
    RawModeLayout {
        image: raw_region(&value.image),
        title: raw_region(&value.title),
        body: raw_region(&value.body),
        effect: raw_region(&value.effect),
        choices: raw_region(&value.choices),
        confirm: raw_region(&value.confirm),
    }
}

fn raw_region(value: &EventPopupRegion) -> RawRegion {
    RawRegion {
        x: value.x,
        y: value.y,
        width: value.width,
        height: value.height,
        font_size: value.font_size,
    }
}

fn invalid(message: impl Into<String>) -> CommandError {
    CommandError::new("INVALID_EVENT_POPUP_LAYOUT", message, false)
}
