use super::*;

pub(super) fn discover_animation_sets(
    root: &Path,
) -> Result<BTreeMap<String, BTreeSet<String>>, CommandError> {
    let mut sets = BTreeMap::<String, BTreeSet<String>>::new();
    let mut case_insensitive_names = BTreeMap::<String, String>::new();
    let entries = fs::read_dir(root)
        .map_err(|error| visual_error(format!("无法枚举国家视觉资产目录：{error}")))?;
    
    for entry in entries {
        let entry = entry.map_err(|error| visual_error(format!("无法读取资产目录项：{error}")))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| visual_error("国家视觉资产文件名必须使用 UTF-8"))?;
        if !looks_like_animation_file_name(&name) {
            continue;
        }
        let file_type = entry
            .file_type()
            .map_err(|error| visual_error(format!("无法读取资产目录项类型：{error}")))?;
        if file_type.is_symlink() || !file_type.is_file() {
            return Err(visual_error(format!(
                "国家视觉资产必须是非符号链接普通文件：{name}"
            )));
        }
        let folded = name.to_lowercase();
        if let Some(existing) = case_insensitive_names.insert(folded, name.clone()) {
            return Err(visual_error(format!(
                "国家视觉资产包含大小写冲突文件：{existing} 与 {name}"
            )));
        }
        let (stem, extension) = parse_animation_file_name(&name)?.ok_or_else(|| {
            visual_error(format!(
                "独立兵种视觉资源的固定前缀、_hd 后缀和扩展名必须使用协议大小写：{name}"
            ))
        })?;
        if !sets
            .entry(stem.clone())
            .or_default()
            .insert(extension.clone())
        {
            return Err(visual_error(format!(
                "独立兵种视觉资源重复：{stem}.{extension}"
            )));
        }
    }
    Ok(sets)
}

pub(super) fn discover_core_files(root: &Path) -> Result<BTreeSet<String>, CommandError> {
    discover_protocol_files(root, &COUNTRY_VISUAL_CORE_DESCRIPTORS, "国家视觉核心")
}

pub(super) fn discover_protocol_files<const N: usize>(
    root: &Path,
    names: &[&str; N],
    label: &str,
) -> Result<BTreeSet<String>, CommandError> {
    let expected = names
        .iter()
        .map(|file_name| (file_name.to_lowercase(), *file_name))
        .collect::<BTreeMap<_, _>>();
    let mut present = BTreeSet::new();
    let entries = fs::read_dir(root)
        .map_err(|error| visual_error(format!("无法枚举国家视觉资产目录：{error}")))?;
    for entry in entries {
        let entry = entry.map_err(|error| visual_error(format!("无法读取资产目录项：{error}")))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| visual_error("国家视觉资产文件名必须使用 UTF-8"))?;
        let Some(expected_name) = expected.get(&name.to_lowercase()) else {
            continue;
        };
        if name != *expected_name {
            return Err(visual_error(format!(
                "{label}文件必须使用协议大小写 {expected_name}，实际为 {name}"
            )));
        }
        let file_type = entry
            .file_type()
            .map_err(|error| visual_error(format!("无法读取资产目录项类型：{error}")))?;
        if file_type.is_symlink() || !file_type.is_file() {
            return Err(visual_error(format!(
                "{label}文件必须是非符号链接普通文件：{name}"
            )));
        }
        if !present.insert(name.clone()) {
            return Err(visual_error(format!("{label}文件重复：{name}")));
        }
    }
    Ok(present)
}

pub(super) fn looks_like_animation_file_name(file_name: &str) -> bool {
    let Some((stem, extension)) = file_name.rsplit_once('.') else {
        return false;
    };
    if !["xml", "png", "bin"]
        .iter()
        .any(|expected| extension.eq_ignore_ascii_case(expected))
    {
        return false;
    }
    let folded = stem.to_ascii_lowercase();
    folded.ends_with("_hd")
        && ARMY_VISUAL_PREFIXES
            .iter()
            .any(|prefix| folded.starts_with(&format!("{prefix}_")))
}

pub(super) fn parse_animation_file_name(
    file_name: &str,
) -> Result<Option<(String, String)>, CommandError> {
    let Some((stem, extension)) = file_name.rsplit_once('.') else {
        return Ok(None);
    };
    if !["xml", "png", "bin"].contains(&extension) || !stem.ends_with("_hd") {
        return Ok(None);
    }
    let Some(prefix) = ARMY_VISUAL_PREFIXES
        .iter()
        .find(|prefix| stem.starts_with(&format!("{prefix}_")))
    else {
        return Ok(None);
    };
    let country_key = stem
        .strip_prefix(&format!("{prefix}_"))
        .and_then(|value| value.strip_suffix("_hd"))
        .unwrap_or_default();
    if country_key.is_empty()
        || country_key.len() > 128
        || !country_key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    {
        return Err(visual_error(format!(
            "独立兵种视觉资源文件名包含无效国家键：{file_name}"
        )));
    }
    Ok(Some((stem.to_owned(), extension.to_owned())))
}

pub(super) fn parse_atlas_descriptor(
    bytes: &[u8],
    file_name: &str,
) -> Result<ParsedAtlas, CommandError> {
    if bytes.len() as u64 > MAX_DESCRIPTOR_BYTES {
        return Err(visual_error(format!("{file_name} 超过 16 MiB 安全上限")));
    }
    std::str::from_utf8(bytes)
        .map_err(|_| visual_error(format!("{file_name} 必须使用 UTF-8 编码")))?;
    let mut reader = Reader::from_reader(bytes);
    reader.config_mut().trim_text(false);
    let mut texture_file = None;
    let mut sprites = BTreeMap::new();
    let mut duplicate_identical = BTreeSet::new();
    let mut duplicate_conflicting = BTreeSet::new();
    let mut zero_sized = BTreeSet::new();
    let mut images_open = false;
    let mut images_closed = false;
    let mut declaration_seen = false;
    let mut images_content_start = None;
    let mut images_end_start = None;
    let mut events = 0usize;
    loop {
        events = events.saturating_add(1);
        if events > MAX_XML_EVENTS {
            return Err(visual_error(format!(
                "{file_name} XML 事件数量超过安全上限"
            )));
        }
        let event_start = reader.buffer_position() as usize;
        let event = reader
            .read_event()
            .map_err(|error| visual_error(format!("{file_name} XML 无法解析：{error}")))?;
        match event {
            Event::Decl(_) if !declaration_seen && texture_file.is_none() && !images_open => {
                declaration_seen = true;
            }
            Event::Empty(element)
                if element.name().as_ref() == b"Texture"
                    && texture_file.is_none()
                    && !images_open
                    && !images_closed =>
            {
                let attributes = atlas_attributes(&reader, &element, file_name)?;
                ensure_exact_attributes(&attributes, &["name"], file_name, "Texture")?;
                let texture = attributes
                    .get("name")
                    .expect("精确属性校验后 Texture 必须包含 name")
                    .clone();
                validate_flat_file_name(&texture, file_name, "Texture@name")?;
                texture_file = Some(texture);
            }
            Event::Start(element)
                if element.name().as_ref() == b"Images"
                    && texture_file.is_some()
                    && !images_open
                    && !images_closed =>
            {
                let attributes = atlas_attributes(&reader, &element, file_name)?;
                ensure_exact_attributes(&attributes, &[], file_name, "Images")?;
                images_open = true;
                images_content_start = Some(reader.buffer_position() as usize);
            }
            Event::Empty(element)
                if element.name().as_ref() == b"Image" && images_open && !images_closed =>
            {
                let attributes = atlas_attributes(&reader, &element, file_name)?;
                ensure_exact_attributes(
                    &attributes,
                    &["name", "x", "y", "w", "h", "refx", "refy"],
                    file_name,
                    "Image",
                )?;
                let sprite = AtlasSpriteContract {
                    name: required_atlas_value(&attributes, "name").to_owned(),
                    x: parse_u32_attribute(&attributes, "x", file_name)?,
                    y: parse_u32_attribute(&attributes, "y", file_name)?,
                    width: parse_u32_attribute(&attributes, "w", file_name)?,
                    height: parse_u32_attribute(&attributes, "h", file_name)?,
                    reference_x: parse_i32_attribute(&attributes, "refx", file_name)?,
                    reference_y: parse_i32_attribute(&attributes, "refy", file_name)?,
                };
                validate_sprite_name(&sprite.name, file_name)?;
                
                if let Some(effective) = sprites.get(&sprite.name) {
                    if effective == &sprite {
                        duplicate_identical.insert(sprite.name.clone());
                    } else {
                        duplicate_conflicting.insert(sprite.name.clone());
                    }
                    continue;
                }
                if sprite.width == 0 || sprite.height == 0 {
                    zero_sized.insert(sprite.name.clone());
                }
                sprites.insert(sprite.name.clone(), sprite);
            }
            Event::End(element)
                if element.name().as_ref() == b"Images" && images_open && !images_closed =>
            {
                images_open = false;
                images_closed = true;
                images_end_start = Some(event_start);
            }
            Event::Text(text) => {
                let decoded = text
                    .decode()
                    .map_err(|error| visual_error(format!("{file_name} 文本无法解码：{error}")))?;
                if !decoded.trim().is_empty() {
                    return Err(visual_error(format!(
                        "{file_name} Atlas 节点外或 Images 内不能包含非空文本"
                    )));
                }
            }
            Event::Comment(_) => {}
            Event::DocType(_) | Event::GeneralRef(_) => {
                return Err(visual_error(format!("{file_name} 禁止 DTD 或实体声明")));
            }
            Event::Eof => break,
            _ => {
                return Err(visual_error(format!(
                    "{file_name} 必须是一个 Texture 片段后跟一个只含空 Image 节点的 Images 片段"
                )));
            }
        }
    }
    if texture_file.is_none() || images_open || !images_closed || sprites.is_empty() {
        return Err(visual_error(format!(
            "{file_name} 缺少完整 Texture/Images Atlas 片段或图集项为空"
        )));
    }
    let mut compatibility_warnings = Vec::new();
    if !duplicate_conflicting.is_empty() {
        compatibility_warnings.push(atlas_compatibility_warning(
            file_name,
            &duplicate_conflicting,
            "个同名 Image 的坐标或尺寸冲突；已按原版运行时的首项生效规则解析，其余声明保持在源文件中",
        ));
    }
    if !duplicate_identical.is_empty() {
        compatibility_warnings.push(atlas_compatibility_warning(
            file_name,
            &duplicate_identical,
            "个同名 Image 重复声明；已按原版运行时的首项生效规则解析，其余声明保持在源文件中",
        ));
    }
    if !zero_sized.is_empty() {
        compatibility_warnings.push(atlas_compatibility_warning(
            file_name,
            &zero_sized,
            "个 Image 是零尺寸占位；已保留运行时身份，但该项在替换为有效图片前不可预览",
        ));
    }
    Ok(ParsedAtlas {
        texture_file: texture_file.expect("Atlas 完整性校验后必须存在纹理"),
        sprites,
        compatibility_warnings,
        images_content_start: images_content_start
            .expect("Atlas 完整性校验后必须存在 Images 内容起点"),
        images_end_start: images_end_start.expect("Atlas 完整性校验后必须存在 Images 结束位置"),
    })
}

fn atlas_compatibility_warning(
    file_name: &str,
    sprite_names: &BTreeSet<String>,
    message: &str,
) -> String {
    let visible = sprite_names.iter().take(8).cloned().collect::<Vec<_>>().join("、");
    let remaining = sprite_names.len().saturating_sub(8);
    let suffix = if remaining == 0 {
        String::new()
    } else {
        format!("等（另有 {remaining} 项）")
    };
    format!(
        "{file_name} 包含 {}{message}：{visible}{suffix}",
        sprite_names.len()
    )
}

pub(super) fn insert_alias_sprites(
    bytes: &[u8],
    images_end_start: usize,
    atlas: &CountryVisualAtlasContract,
    mutations: &[&CountryVisualAliasMutation],
) -> Result<Vec<u8>, CommandError> {
    if images_end_start > bytes.len() {
        return Err(CommandError::internal("Atlas Images 结束位置越出文档"));
    }
    let line_start = bytes[..images_end_start]
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |index| index + 1);
    let closing_indent = &bytes[line_start..images_end_start];
    let (insert_at, closing_indent) = if closing_indent
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
    {
        (line_start, closing_indent)
    } else {
        (images_end_start, &[][..])
    };
    let newline = if bytes.windows(2).any(|window| window == b"\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let needs_leading_newline = insert_at > 0 && !matches!(bytes[insert_at - 1], b'\r' | b'\n');
    let child_indent = [closing_indent, b"  "].concat();
    let mut fragment = Vec::new();
    if needs_leading_newline {
        fragment.extend_from_slice(newline.as_bytes());
    }
    for mutation in mutations {
        let source = atlas
            .sprites
            .get(&mutation.source_sprite)
            .expect("视觉别名来源已经预检存在");
        let escaped_name = quick_xml::escape::escape(&mutation.target_sprite);
        fragment.extend_from_slice(&child_indent);
        fragment.extend_from_slice(
            format!(
                "<Image name=\"{escaped_name}\" x=\"{}\" y=\"{}\" w=\"{}\" h=\"{}\" refx=\"{}\" refy=\"{}\" />",
                source.x,
                source.y,
                source.width,
                source.height,
                source.reference_x,
                source.reference_y
            )
            .as_bytes(),
        );
        fragment.extend_from_slice(newline.as_bytes());
    }
    fragment.extend_from_slice(closing_indent);

    let mut rewritten = Vec::with_capacity(bytes.len().saturating_add(fragment.len()));
    rewritten.extend_from_slice(&bytes[..insert_at]);
    rewritten.extend_from_slice(&fragment);
    rewritten.extend_from_slice(&bytes[images_end_start..]);
    Ok(rewritten)
}

pub(super) fn verify_alias_result(
    before: &CountryVisualAtlasContract,
    after: &ParsedAtlas,
    mutations: &[&CountryVisualAliasMutation],
    descriptor_file: &str,
) -> Result<(), CommandError> {
    if after.texture_file != before.texture_file {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("{descriptor_file} 的视觉别名写入意外改变纹理引用"),
            false,
        ));
    }
    let mut expected = before.sprites.clone();
    for mutation in mutations {
        let mut alias = before
            .sprites
            .get(&mutation.source_sprite)
            .expect("视觉别名来源已经预检存在")
            .clone();
        alias.name.clone_from(&mutation.target_sprite);
        if expected.insert(alias.name.clone(), alias).is_some() {
            return Err(CommandError::internal("视觉别名目标在复检阶段意外重复"));
        }
    }
    if after.sprites != expected {
        return Err(CommandError::new(
            "WORKING_COPY_VERIFICATION_FAILED",
            format!("{descriptor_file} 的视觉别名写入结果与目标集合不一致"),
            false,
        ));
    }
    Ok(())
}

pub(super) fn atlas_attributes(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
    file_name: &str,
) -> Result<BTreeMap<String, String>, CommandError> {
    let mut attributes = BTreeMap::new();
    for attribute in element.attributes().with_checks(true) {
        let attribute = attribute
            .map_err(|error| visual_error(format!("{file_name} XML 属性无效：{error}")))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| visual_error(format!("{file_name} XML 属性名必须使用 UTF-8")))?
            .to_owned();
        let value = attribute
            .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| visual_error(format!("{file_name} XML 属性无法解码：{error}")))?
            .into_owned();
        if attributes.insert(key.clone(), value).is_some() {
            return Err(visual_error(format!(
                "{file_name} XML 节点包含重复属性 {key}"
            )));
        }
    }
    Ok(attributes)
}

pub(super) fn ensure_exact_attributes(
    attributes: &BTreeMap<String, String>,
    expected: &[&str],
    file_name: &str,
    element: &str,
) -> Result<(), CommandError> {
    let actual = attributes
        .keys()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let expected = expected.iter().copied().collect::<BTreeSet<_>>();
    if actual != expected {
        return Err(visual_error(format!(
            "{file_name} 的 {element} 属性集合不受 country-visuals-v1 支持"
        )));
    }
    Ok(())
}

pub(super) fn required_atlas_value<'a>(
    attributes: &'a BTreeMap<String, String>,
    name: &str,
) -> &'a str {
    attributes
        .get(name)
        .expect("精确属性校验后必需属性必须存在")
}

pub(super) fn parse_u32_attribute(
    attributes: &BTreeMap<String, String>,
    name: &str,
    file_name: &str,
) -> Result<u32, CommandError> {
    required_atlas_value(attributes, name)
        .parse::<u32>()
        .map_err(|_| visual_error(format!("{file_name} 的 Image@{name} 必须是无符号整数")))
}

pub(super) fn parse_i32_attribute(
    attributes: &BTreeMap<String, String>,
    name: &str,
    file_name: &str,
) -> Result<i32, CommandError> {
    required_atlas_value(attributes, name)
        .parse::<i32>()
        .map_err(|_| visual_error(format!("{file_name} 的 Image@{name} 必须是有符号整数")))
}

pub(super) fn validate_sprite_name(name: &str, file_name: &str) -> Result<(), CommandError> {
    if name.is_empty()
        || name.trim() != name
        || name.chars().count() > 255
        || name.chars().any(char::is_control)
        || name.contains('/')
        || name.contains('\\')
    {
        return Err(visual_error(format!(
            "{file_name} 的 Image@name 必须是 1 到 255 个字符的平面资源名"
        )));
    }
    Ok(())
}

pub(super) fn validate_flat_file_name(
    value: &str,
    file_name: &str,
    field: &str,
) -> Result<(), CommandError> {
    if value.is_empty()
        || value.trim() != value
        || value.chars().count() > 255
        || value.chars().any(char::is_control)
        || Path::new(value).file_name().and_then(|name| name.to_str()) != Some(value)
    {
        return Err(visual_error(format!(
            "{file_name} 的 {field} 必须是安全的平面文件名"
        )));
    }
    Ok(())
}
