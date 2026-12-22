
use domain::CommandError;
use image::{Rgba, RgbaImage};

use super::support::{invalid, limit, MAX_IMAGE_DIMENSION, MAX_IMAGE_PIXELS};

const ETC1_MODIFIERS: [[i32; 4]; 8] = [
    [2, 8, -2, -8],
    [5, 17, -5, -17],
    [9, 29, -9, -29],
    [13, 42, -13, -42],
    [18, 60, -18, -60],
    [24, 80, -24, -80],
    [33, 106, -33, -106],
    [47, 183, -47, -183],
];

pub(crate) fn decode_pkm_etc1(bytes: &[u8]) -> Result<RgbaImage, CommandError> {
    if bytes.len() < 16 || !matches!(&bytes[..6], b"PKM 10" | b"PKM 20") {
        return Err(invalid("PKM 文件头无效或版本不受支持"));
    }
    let format = u16::from_be_bytes([bytes[6], bytes[7]]);
    if format != 0 {
        return Err(invalid(format!(
            "PKM 仅支持 ETC1 RGB 格式 0，实际为 {format}"
        )));
    }
    let encoded_width = u32::from(u16::from_be_bytes([bytes[8], bytes[9]]));
    let encoded_height = u32::from(u16::from_be_bytes([bytes[10], bytes[11]]));
    let width = u32::from(u16::from_be_bytes([bytes[12], bytes[13]]));
    let height = u32::from(u16::from_be_bytes([bytes[14], bytes[15]]));
    if width == 0
        || height == 0
        || encoded_width < width
        || encoded_height < height
        || !encoded_width.is_multiple_of(4)
        || !encoded_height.is_multiple_of(4)
        || encoded_width > MAX_IMAGE_DIMENSION
        || encoded_height > MAX_IMAGE_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_IMAGE_PIXELS
    {
        return Err(invalid("PKM 编码尺寸、原始尺寸或像素预算无效"));
    }
    let block_columns = encoded_width / 4;
    let block_rows = encoded_height / 4;
    let payload_bytes = u64::from(block_columns)
        .checked_mul(u64::from(block_rows))
        .and_then(|blocks| blocks.checked_mul(8))
        .ok_or_else(|| limit("PKM 数据长度计算溢出"))?;
    let expected = 16u64
        .checked_add(payload_bytes)
        .ok_or_else(|| limit("PKM 文件长度计算溢出"))?;
    if bytes.len() as u64 != expected {
        return Err(invalid(format!(
            "PKM 文件长度无效：期望 {expected}，实际 {}",
            bytes.len()
        )));
    }
    let mut image = RgbaImage::new(width, height);
    for block_y in 0..block_rows {
        for block_x in 0..block_columns {
            let block_index = u64::from(block_y) * u64::from(block_columns) + u64::from(block_x);
            let offset = usize::try_from(16 + block_index * 8)
                .map_err(|_| limit("PKM 块偏移超出平台范围"))?;
            decode_etc1_block(
                &bytes[offset..offset + 8],
                &mut image,
                block_x * 4,
                block_y * 4,
            )?;
        }
    }
    Ok(image)
}

fn decode_etc1_block(
    block: &[u8],
    image: &mut RgbaImage,
    base_x: u32,
    base_y: u32,
) -> Result<(), CommandError> {
    let high = u32::from_be_bytes(
        block[..4]
            .try_into()
            .map_err(|_| invalid("ETC1 高位块被截断"))?,
    );
    let low = u32::from_be_bytes(
        block[4..]
            .try_into()
            .map_err(|_| invalid("ETC1 低位块被截断"))?,
    );
    let differential = (high >> 1) & 1 != 0;
    let flip = high & 1 != 0;
    let table_a = ETC1_MODIFIERS[((high >> 5) & 7) as usize];
    let table_b = ETC1_MODIFIERS[((high >> 2) & 7) as usize];
    let (color_a, color_b) = if differential {
        let red = ((high >> 27) & 31) as i32;
        let green = ((high >> 19) & 31) as i32;
        let blue = ((high >> 11) & 31) as i32;
        let red_delta = signed_three(((high >> 24) & 7) as i32);
        let green_delta = signed_three(((high >> 16) & 7) as i32);
        let blue_delta = signed_three(((high >> 8) & 7) as i32);
        (
            [extend_five(red), extend_five(green), extend_five(blue)],
            [
                extend_five((red + red_delta).clamp(0, 31)),
                extend_five((green + green_delta).clamp(0, 31)),
                extend_five((blue + blue_delta).clamp(0, 31)),
            ],
        )
    } else {
        (
            [
                extend_four(((high >> 28) & 15) as i32),
                extend_four(((high >> 20) & 15) as i32),
                extend_four(((high >> 12) & 15) as i32),
            ],
            [
                extend_four(((high >> 24) & 15) as i32),
                extend_four(((high >> 16) & 15) as i32),
                extend_four(((high >> 8) & 15) as i32),
            ],
        )
    };
    for pixel_y in 0..4u32 {
        for pixel_x in 0..4u32 {
            let target_x = base_x + pixel_x;
            let target_y = base_y + pixel_y;
            if target_x >= image.width() || target_y >= image.height() {
                continue;
            }
            let pixel_index = pixel_x * 4 + pixel_y;
            let code = (((low >> (pixel_index + 16)) & 1) << 1) | ((low >> pixel_index) & 1);
            let use_a = if flip { pixel_y < 2 } else { pixel_x < 2 };
            let color = if use_a { color_a } else { color_b };
            let modifier = if use_a { table_a } else { table_b }[code as usize];
            image.put_pixel(
                target_x,
                target_y,
                Rgba([
                    (color[0] + modifier).clamp(0, 255) as u8,
                    (color[1] + modifier).clamp(0, 255) as u8,
                    (color[2] + modifier).clamp(0, 255) as u8,
                    255,
                ]),
            );
        }
    }
    Ok(())
}

fn extend_four(value: i32) -> i32 {
    (value << 4) | value
}

fn extend_five(value: i32) -> i32 {
    (value << 3) | (value >> 2)
}

fn signed_three(value: i32) -> i32 {
    if value & 4 != 0 {
        value - 8
    } else {
        value
    }
}
