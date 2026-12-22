
use domain::CommandError;
use std::collections::BTreeSet;

const EXTENDED_MARKER: i32 = -2;
const LEGACY_SLOTS: usize = 16;

fn invalid(message: &str) -> CommandError {
    CommandError::new("INVALID_NATIVE_PACKAGE", message, false)
}

fn word(bytes: &[u8], index: usize) -> Result<i32, CommandError> {
    let start = index
        .checked_mul(4)
        .ok_or_else(|| invalid("邻接偏移溢出"))?;
    let end = start
        .checked_add(4)
        .ok_or_else(|| invalid("邻接偏移溢出"))?;
    Ok(i32::from_le_bytes(
        bytes
            .get(start..end)
            .ok_or_else(|| invalid("邻接数据被截断"))?
            .try_into()
            .unwrap(),
    ))
}



pub(crate) fn decode_adjacency_records(
    bytes: &[u8],
    require_canonical_padding: bool,
) -> Result<Vec<Vec<i32>>, CommandError> {
    if bytes.len() % 4 != 0 {
        return Err(invalid("邻接文件长度无效"));
    }
    let marker = word(bytes, 0)?;
    let extended = marker == EXTENDED_MARKER;
    let count = if extended { word(bytes, 1)? } else { marker };
    if count < 0 {
        return Err(invalid("邻接版本或地块数量无效"));
    }
    let count = count as usize;
    let mut rows = Vec::new();
    if extended {
        let total = word(bytes, 2)?;
        if total < 0 {
            return Err(invalid("邻接总数量无效"));
        }
        let base = count
            .checked_add(4)
            .ok_or_else(|| invalid("邻接长度溢出"))?;
        if base
            .checked_add(total as usize)
            .and_then(|n| n.checked_mul(4))
            != Some(bytes.len())
            || word(bytes, 3)? != 0
            || word(bytes, 3 + count)? != total
        {
            return Err(invalid("可变长邻接偏移或长度无效"));
        }
        rows.reserve(count);
        for area_id in 0..count {
            let start = word(bytes, 3 + area_id)?;
            let end = word(bytes, 4 + area_id)?;
            if start < 0
                || end < start
                || end > total
                || (end - start) as usize > count.saturating_sub(1)
            {
                return Err(invalid("可变长邻接行偏移无效"));
            }
            let mut row = Vec::with_capacity((end - start) as usize);
            for index in start..end {
                row.push(word(bytes, base + index as usize)?);
            }
            rows.push(row);
        }
    } else {
        if count
            .checked_mul(LEGACY_SLOTS + 1)
            .and_then(|n| n.checked_add(1))
            .and_then(|n| n.checked_mul(4))
            != Some(bytes.len())
        {
            return Err(invalid("旧版邻接文件长度与表头不一致"));
        }
        rows.reserve(count);
        for area_id in 0..count {
            let base = 1 + area_id * (LEGACY_SLOTS + 1);
            let length = word(bytes, base)?;
            if !(0..=LEGACY_SLOTS as i32).contains(&length) {
                return Err(invalid("旧版邻接数量无效"));
            }
            let mut row = Vec::with_capacity(length as usize);
            for index in 0..LEGACY_SLOTS {
                let neighbor = word(bytes, base + 1 + index)?;
                if index < length as usize {
                    row.push(neighbor);
                } else if require_canonical_padding && neighbor != -1 {
                    return Err(invalid("邻接填充数据无效"));
                }
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

pub(crate) fn decode_native_adjacency(
    bytes: &[u8],
    area_count: u32,
    require_canonical_padding: bool,
) -> Result<Vec<Vec<u32>>, CommandError> {
    let rows = decode_adjacency_records(bytes, require_canonical_padding)?;
    if rows.len() != area_count as usize {
        return Err(invalid("邻接数据与地图地块数量不一致"));
    }
    rows.into_iter()
        .enumerate()
        .map(|(area_id, row)| {
            let mut unique = BTreeSet::new();
            row.into_iter()
                .map(|id| {
                    if id < 0
                        || id >= area_count as i32
                        || id as usize == area_id
                        || !unique.insert(id)
                    {
                        return Err(invalid("邻接地块包含越界、自环或重复项"));
                    }
                    Ok(id as u32)
                })
                .collect()
        })
        .collect()
}

pub(crate) fn encode_native_adjacency(rows: &[Vec<u32>]) -> Result<Vec<u8>, CommandError> {
    let count = i32::try_from(rows.len()).map_err(|_| invalid("邻接地块数量超出 i32 范围"))?;
    let mut total = 0i32;
    for (area_id, row) in rows.iter().enumerate() {
        let mut unique = BTreeSet::new();
        for &id in row {
            if id >= count as u32 || id as usize == area_id || !unique.insert(id) {
                return Err(invalid("邻接地块包含越界、自环或重复项"));
            }
        }
        total = total
            .checked_add(i32::try_from(row.len()).map_err(|_| invalid("邻接数量溢出"))?)
            .ok_or_else(|| invalid("邻接总数量超出 i32 范围"))?;
    }
    let extended = rows.iter().any(|row| row.len() > LEGACY_SLOTS);
    let words = if extended {
        rows.len()
            .checked_add(4)
            .and_then(|n| n.checked_add(total as usize))
    } else {
        rows.len()
            .checked_mul(LEGACY_SLOTS + 1)
            .and_then(|n| n.checked_add(1))
    };
    let capacity = words
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| invalid("邻接长度溢出"))?;
    let mut bytes = Vec::with_capacity(capacity);
    if extended {
        for value in [EXTENDED_MARKER, count, total, 0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let mut offset = 0i32;
        for row in rows {
            offset += row.len() as i32;
            bytes.extend_from_slice(&offset.to_le_bytes());
        }
        for row in rows {
            for &id in row {
                bytes.extend_from_slice(&(id as i32).to_le_bytes());
            }
        }
    } else {
        bytes.extend_from_slice(&count.to_le_bytes());
        for row in rows {
            bytes.extend_from_slice(&(row.len() as i32).to_le_bytes());
            for index in 0..LEGACY_SLOTS {
                bytes.extend_from_slice(
                    &row.get(index)
                        .map(|&id| id as i32)
                        .unwrap_or(-1)
                        .to_le_bytes(),
                );
            }
        }
    }
    Ok(bytes)
}

pub fn canonicalize_native_adjacency_padding(
    bytes: Vec<u8>,
    area_count: u32,
) -> Result<Vec<u8>, CommandError> {
    encode_native_adjacency(&decode_native_adjacency(&bytes, area_count, false)?)
}

pub(crate) fn adjacency_semantically_equal(left: &[u8], right: &[u8]) -> bool {
    let (Ok(left), Ok(right)) = (
        decode_adjacency_records(left, false),
        decode_adjacency_records(right, false),
    ) else {
        return false;
    };
    left.len() == right.len()
        && left.iter().zip(&right).all(|(a, b)| {
            let unique = a.iter().copied().collect::<BTreeSet<_>>();
            unique.len() == a.len() && a.len() == b.len() && unique == b.iter().copied().collect()
        })
}
