use super::mesh::hypot;

pub fn barriers(ink: &[u8], fills: &[i16], w: usize, h: usize) -> Vec<u8> {
    let mut result = ink.to_vec();
    let offsets = [
        -(w as isize),
        -(w as isize) + 1,
        1,
        w as isize + 1,
        w as isize,
        w as isize - 1,
        -1,
        -(w as isize) - 1,
    ];
    let mut tables = [[false; 256]; 2];
    for mask in 0..256 {
        let p: Vec<_> = (0..8).map(|i| (mask >> i) & 1).collect();
        let count: usize = p.iter().sum();
        let transitions = (0..8).filter(|&i| p[i] == 0 && p[(i + 1) % 8] != 0).count();
        if (2..=6).contains(&count) && transitions == 1 {
            tables[0][mask] = p[0] * p[2] * p[4] == 0 && p[2] * p[4] * p[6] == 0;
            tables[1][mask] = p[0] * p[2] * p[6] == 0 && p[0] * p[4] * p[6] == 0;
        }
    }
    let mut candidates = Vec::new();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let c = y * w + x;
            if result[c] != 0 {
                candidates.push(c);
            }
        }
    }
    let mut removed = Vec::new();
    let mut changed = true;
    while changed {
        changed = false;
        for table in &tables {
            removed.clear();
            for &c in &candidates {
                if result[c] == 0 {
                    continue;
                }
                let mut mask = 0;
                for (i, &d) in offsets.iter().enumerate() {
                    mask |= (result[(c as isize + d) as usize] as usize) << i;
                }
                if table[mask] {
                    removed.push(c);
                }
            }
            changed |= !removed.is_empty();
            for &c in &removed {
                result[c] = 0;
            }
        }
    }
    let original = result.clone();
    let mut repairs = Vec::new();
    for sy in -6i32..=6 {
        for sx in -6i32..=6 {
            let distance = hypot(&[sx as f64, sy as f64]);
            if (1.5..=6.0).contains(&distance) {
                repairs.push((sx, sy, distance));
            }
        }
    }
    for y in 0..h {
        for x in 0..w {
            let c = y * w + x;
            if original[c] == 0 {
                continue;
            }
            let (mut dx, mut dy, mut count) = (0i32, 0i32, 0usize);
            for sy in -1i32..=1 {
                for sx in -1i32..=1 {
                    let (nx, ny) = (x as i32 + sx, y as i32 + sy);
                    if sx == 0 && sy == 0 || nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    if original[ny as usize * w + nx as usize] != 0 {
                        dx -= sx;
                        dy -= sy;
                        count += 1;
                    }
                }
            }
            let mut around = [0u8; 8];
            for (i, &d) in offsets.iter().enumerate() {
                let n = c as isize + d;
                if n >= 0
                    && (n as usize) < original.len()
                    && ((n as usize % w) as isize - x as isize).abs() <= 1
                {
                    around[i] = original[n as usize];
                }
            }
            let branches = (0..8)
                .filter(|&i| around[i] == 0 && around[(i + 1) % 8] != 0)
                .count();
            if branches != 1 || count > 3 || dx == 0 && dy == 0 {
                continue;
            }
            let (mut wx, mut wy, mut ix, mut iy) = (x as i32, y as i32, -dx, -dy);
            let mut walked = vec![c];
            for _ in 0..4 {
                let (mut nx, mut ny, mut best) = (wx, wy, f64::NEG_INFINITY);
                for sy in -1i32..=1 {
                    for sx in -1i32..=1 {
                        let (a, b) = (wx + sx, wy + sy);
                        if sx == 0 && sy == 0 || a < 0 || b < 0 || a >= w as i32 || b >= h as i32 {
                            continue;
                        }
                        let n = b as usize * w + a as usize;
                        if original[n] == 0 || walked.contains(&n) {
                            continue;
                        }
                        let score = (sx * ix + sy * iy) as f64 / hypot(&[sx as f64, sy as f64]);
                        if score > best {
                            best = score;
                            nx = a;
                            ny = b;
                        }
                    }
                }
                if !best.is_finite() {
                    break;
                }
                ix = nx - wx;
                iy = ny - wy;
                wx = nx;
                wy = ny;
                walked.push(wy as usize * w + wx as usize);
            }
            dx = x as i32 - wx;
            dy = y as i32 - wy;
            let direction = hypot(&[dx as f64, dy as f64]);
            let (mut best, mut tx, mut ty) = (f64::INFINITY, x as i32, y as i32);
            for &(sx, sy, distance) in &repairs {
                if (sx * dx + sy * dy) as f64 / (distance * direction) < 0.5 {
                    continue;
                }
                let (nx, ny) = (x as i32 + sx, y as i32 + sy);
                let outside = nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32;
                if !outside {
                    let n = ny as usize * w + nx as usize;
                    if original[n] == 0 && fills[n] == fills[c]
                        || distance > 3.2 && fills[n] == fills[c]
                    {
                        continue;
                    }
                }
                if distance < best {
                    best = distance;
                    tx = nx;
                    ty = ny;
                }
            }
            if !best.is_finite() {
                continue;
            }
            let steps = (best * 2.0).ceil() as usize;
            for i in 1..=steps {
                let nx = (x as f64 + (tx - x as i32) as f64 * i as f64 / steps as f64 + 0.5).floor()
                    as i32;
                let ny = (y as f64 + (ty - y as i32) as f64 * i as f64 / steps as f64 + 0.5).floor()
                    as i32;
                if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                    let n = ny as usize * w + nx as usize;
                    if fills[n] == fills[c] {
                        result[n] = 1;
                    }
                }
            }
        }
    }
    result
}
