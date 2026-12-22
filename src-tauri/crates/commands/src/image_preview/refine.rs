use super::{
    mesh::{hypot, Mesh, Point},
    spatial::{Bounds, Index},
    Input,
};

fn cosine(a: Point, p: Point, b: Point) -> f64 {
    let (ax, ay, bx, by) = (a.x - p.x, a.y - p.y, b.x - p.x, b.y - p.y);
    (ax * bx + ay * by) / (hypot(&[ax, ay]) * hypot(&[bx, by])).max(1e-9)
}
fn cross(a: Point, b: Point, p: Point) -> f64 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

pub fn constrain(mesh: &mut Mesh, changed: Option<&[bool]>) -> Result<(), String> {
    constrain_indexed(mesh, changed, None, None)
}

pub fn preserve_narrow_terrain(mesh: &mut Mesh, image: &Input) {
    let (w,h)=(image.width,image.height);
    let terrain=|x:usize,y:usize| {let id=image.ids[y*w+x];if id<0 {-1} else {image.terrain[id as usize] as i16}};
    for v in &mut mesh.vertices {
        let (x,y)=(v.source.x as usize,v.source.y as usize);
        let mut narrow=false;
        for cy in y.saturating_sub(1)..=(y.min(h-1)) {for cx in x.saturating_sub(1)..=(x.min(w-1)) {
            if cx==0||cy==0||cx+1>=w||cy+1>=h {continue;}
            let kind=terrain(cx,cy);if kind<0 {continue;}
            let same=[terrain(cx-1,cy),terrain(cx+1,cy),terrain(cx,cy-1),terrain(cx,cy+1)].iter().filter(|&&t| t==kind).count();
            narrow|=same<=2;
        }}
        if narrow {
            
            
            let dx=v.fitted.x-v.source.x;let dy=v.fitted.y-v.source.y;
            let factor=(0.2/dx.abs().max(dy.abs()).max(0.2)).min(1.0);
            v.fitted=Point{x:v.source.x+dx*factor,y:v.source.y+dy*factor};
        }
    }
}

pub fn constrain_generated(mesh: &mut Mesh, movable: &[bool]) -> Result<(), String> {
    constrain_indexed(mesh, Some(movable), None, Some(movable))
}

fn constrain_indexed(
    mesh: &mut Mesh,
    changed: Option<&[bool]>,
    stable: Option<(&Index, usize)>,
    movable: Option<&[bool]>,
) -> Result<(), String> {
    let mut index = Index::new(mesh, true, |id| stable.is_none_or(|(_, count)| id >= count));
    let mut nearby = Vec::new();
    let mut pairs = Vec::new();
    let changes = |a: usize, b: usize| changed.is_none_or(|c| c[a] || c[b]);
    for (id, e) in mesh.edges.iter().enumerate() {
        if e.children.is_some() || !changes(e.a, e.b) {
            continue;
        }
        let a = &mesh.vertices[e.a];
        let b = &mesh.vertices[e.b];
        let bounds = Bounds::points(&[a.source, a.fitted, b.source, b.fitted]);
        index.query(bounds, &mut nearby);
        if let Some((stable, _)) = stable {
            stable.visit(bounds, |id| {
                nearby.push(id);
                true
            });
        }
        for &other in &nearby {
            let f = &mesh.edges[other];
            if f.children.is_some() {
                continue;
            }
            if other <= id && changes(f.a, f.b)
                || e.a == f.a
                || e.a == f.b
                || e.b == f.a
                || e.b == f.b
            {
                continue;
            }
            pairs.push((id, other));
        }
    }
    let mut corners = Vec::new();
    for (id, v) in mesh.vertices.iter().enumerate() {
        for left in 0..v.degree {
            for right in left + 1..v.degree {
                let (a, b) = (v.neighbors[left], v.neighbors[right]);
                if changed.is_some_and(|c| !c[id] && !c[a] && !c[b]) {
                    continue;
                }
                let source_cross = if movable.is_some_and(|c| c[id] && v.degree == 2) { 0.0 }
                    else { cross(v.source, mesh.vertices[a].source, mesh.vertices[b].source) };
                let constrain_angle = cosine(mesh.vertices[a].source, v.source, mesh.vertices[b].source) < 0.25;
                if constrain_angle || source_cross.abs() > 1e-12 {
                    corners.push((id, a, b, source_cross, constrain_angle));
                }
            }
        }
    }
    let checked_edges: Vec<_> = mesh
        .edges
        .iter()
        .filter(|e| e.children.is_none() && changes(e.a, e.b))
        .map(|e| (e.a, e.b))
        .collect();
    let mut moved = changed.map(|c| c.to_vec());
    let mut flags = vec![false; mesh.vertices.len()];
    for pass in 0..mesh.vertices.len() + 6 {
        flags.fill(false);
        let mut any = false;
        let touched = |ids: &[usize]| moved.as_ref().is_none_or(|c| ids.iter().any(|&i| c[i]));
        for &(id, a, b, source_cross, constrain_angle) in &corners {
            if touched(&[id, a, b])
                && (constrain_angle && cosine(
                    mesh.vertices[a].fitted,
                    mesh.vertices[id].fitted,
                    mesh.vertices[b].fitted,
                ) > 0.5 || source_cross * cross(
                    mesh.vertices[id].fitted,
                    mesh.vertices[a].fitted,
                    mesh.vertices[b].fitted,
                ) < -1e-12)
            {
                flags[id] = true;
                flags[a] = true;
                flags[b] = true;
                any = true;
            }
        }
        for &(a_id, b_id) in &checked_edges {
            if !touched(&[a_id, b_id]) {
                continue;
            }
            let a = mesh.vertices[a_id].fitted;
            let b = mesh.vertices[b_id].fitted;
            if hypot(&[a.x - b.x, a.y - b.y]) < 0.02 {
                flags[a_id] = true;
                flags[b_id] = true;
                any = true;
            }
        }
        for &(ei, fi) in &pairs {
            let e = &mesh.edges[ei];
            let f = &mesh.edges[fi];
            if !touched(&[e.a, e.b, f.a, f.b]) {
                continue;
            }
            let (a, b, c, d) = (
                mesh.vertices[e.a].fitted,
                mesh.vertices[e.b].fitted,
                mesh.vertices[f.a].fitted,
                mesh.vertices[f.b].fitted,
            );
            if cross(a, b, c) * cross(a, b, d) >= -1e-12
                || cross(c, d, a) * cross(c, d, b) >= -1e-12
            {
                continue;
            }
            flags[e.a] = true;
            flags[e.b] = true;
            flags[f.a] = true;
            flags[f.b] = true;
            any = true;
        }
        if !any {
            return Ok(());
        }
        let mut corrected = false;
        for (id, v) in mesh.vertices.iter_mut().enumerate() {
            if !flags[id] || movable.is_some_and(|c| !c[id]) {
                continue;
            }
            if v.fitted.x == v.source.x && v.fitted.y == v.source.y {
                flags[id] = false;
                continue;
            }
            v.fitted = if pass < 6 {
                Point {
                    x: (v.fitted.x + v.source.x) / 2.0,
                    y: (v.fitted.y + v.source.y) / 2.0,
                }
            } else {
                v.source
            };
            corrected = true;
        }
        if !corrected {
            break;
        }
        moved = Some(flags.clone());
    }
    Err("Source contour planarity constraint failed".into())
}

pub fn ridges(image: &Input) -> Vec<(usize, Point)> {
    let (w, h) = (image.width, image.height);
    let mut strength = vec![0f32; w * h];
    let mut marked = vec![false; w * h];
    let mut points = vec![Point::default(); w * h];
    for (cell, s) in strength.iter_mut().enumerate() {
        let id = image.pixel_fills[cell];
        if id < 0 {
            continue;
        }
        let c = &image.rgba[cell * 4..cell * 4 + 3];
        if c.iter().max().unwrap() - c.iter().min().unwrap() > 12 {
            continue;
        }
        let f = image.fills[id as usize];
        *s = ((f[0] + f[1] + f[2] - c[0] as f64 - c[1] as f64 - c[2] as f64) / 3.0).max(0.0) as f32;
    }
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let cell = y * w + x;
            let c = strength[cell] as f64;
            if c < 8.0 {
                continue;
            }
            let mut curvature = 0f64;
            for (dx, dy) in [(1isize, 0isize), (0, 1), (1, 1), (1, -1)] {
                let step = dy * w as isize + dx;
                let l = strength[(cell as isize - step) as usize] as f64;
                let r = strength[(cell as isize + step) as usize] as f64;
                if c < l || c < r || 2.0 * c - l - r <= curvature.max(3.0) {
                    continue;
                }
                curvature = 2.0 * c - l - r;
                let shift = (0.5 * (l - r) / (l - 2.0 * c + r)).clamp(-0.5, 0.5);
                marked[cell] = true;
                points[cell] = Point {
                    x: x as f64 + 0.5 + dx as f64 * shift,
                    y: y as f64 + 0.5 + dy as f64 * shift,
                };
            }
        }
    }
    let mut result = Vec::new();
    let mut queue = Vec::new();
    for cell in 0..w * h {
        if !marked[cell] {
            continue;
        }
        queue.clear();
        queue.push(cell);
        marked[cell] = false;
        let mut strong = false;
        let mut head = 0;
        while head < queue.len() {
            let current = queue[head];
            head += 1;
            let (x, y) = (current % w, current / w);
            strong |= strength[current] >= 24.0;
            for dy in -1isize..=1 {
                for dx in -1isize..=1 {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                        continue;
                    }
                    let n = ny as usize * w + nx as usize;
                    if marked[n] {
                        marked[n] = false;
                        queue.push(n);
                    }
                }
            }
        }
        if queue.len() < 3 || !strong && queue.len() < 12 {
            continue;
        }
        for &c in &queue {
            result.push((c, points[c]));
        }
    }
    result
}

pub fn coverage(mesh: &mut Mesh, image: &Input, targets: &[(usize, Point)]) -> Result<(), String> {
    let include = |id: usize| {
        let e = &mesh.edges[id];
        e.owners[1] >= 0
            && image.area_fills[e.owners[0] as usize] == image.area_fills[e.owners[1] as usize]
            && image.region_by_area[e.owners[0] as usize]
                != image.region_by_area[e.owners[1] as usize]
    };
    
    
    if !(0..mesh.edges.len()).any(include) {
        for vertex in &mut mesh.vertices {
            vertex.source = vertex.fitted;
        }
        return Ok(());
    }
    let mut stable = None;
    let stable_count = mesh.edges.len();
    for _ in 0..3 {
        for v in &mut mesh.vertices {
            v.source = v.fitted;
        }
        let include = |id: usize| {
            let e = &mesh.edges[id];
            e.owners[1] >= 0
                && image.area_fills[e.owners[0] as usize] == image.area_fills[e.owners[1] as usize]
                && image.region_by_area[e.owners[0] as usize]
                    != image.region_by_area[e.owners[1] as usize]
        };
        let index = Index::new(mesh, false, include);
        let ranks = if image
            .region_by_area
            .iter()
            .enumerate()
            .all(|(id, &region)| id == region)
        {
            index.traversal_ranks(mesh, include)
        } else {
            Vec::new()
        };
        let mut insertions: Vec<Option<(Point, f64, f64)>> = vec![None; mesh.edges.len()];
        let mut order = Vec::new();
        let search = |cell: usize, p: Point| {
            let mut best = None;
            let mut distance = 5f64;
            let mut ratio = 0.0;
            let mut covered = false;
            for radius in [0.8, 5.0] {
                index.visit(Bounds::around(p, radius), |id| {
                    let e = &mesh.edges[id];
                    if image.area_fills[e.owners[0] as usize] as i16 != image.pixel_fills[cell] {
                        return true;
                    }
                    let a = mesh.vertices[e.a].fitted;
                    let b = mesh.vertices[e.b].fitted;
                    let (dx, dy) = (b.x - a.x, b.y - a.y);
                    let squared = dx * dx + dy * dy;
                    let t = if squared == 0.0 {
                        0.0
                    } else {
                        ((p.x - a.x) * dx + (p.y - a.y) * dy) / squared
                    }
                    .clamp(0.0, 1.0);
                    let (ex, ey) = (p.x - a.x - t * dx, p.y - a.y - t * dy);
                    let d2 = ex * ex + ey * ey;
                    if d2 > distance * distance + 1e-10 {
                        return true;
                    }
                    let d = hypot(&[ex, ey]);
                    if d < 0.8 {
                        covered = true;
                        return false;
                    }
                    if radius > 1.0 {
                        let earlier = if d == distance && best.is_some() {
                            if ranks.is_empty() {
                                id < best.unwrap()
                            } else {
                                ranks[id] < ranks[best.unwrap()]
                            }
                        } else {
                            false
                        };
                        if d < distance || earlier {
                            best = Some(id);
                            distance = d;
                            ratio = t;
                        }
                    }
                    true
                });
                if covered {
                    break;
                }
            }
            if covered {
                None
            } else {
                best.map(|id| (id, ratio, distance))
            }
        };
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let chunk = targets.len().div_ceil(workers).max(1);
        let matches = std::thread::scope(|scope| {
            let jobs: Vec<_> = targets
                .chunks(chunk)
                .map(|part| {
                    let search = &search;
                    scope.spawn(move || {
                        part.iter()
                            .map(|&(cell, p)| search(cell, p))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|job| job.join().expect("contour coverage worker"))
                .collect::<Vec<_>>()
        });
        for ((_, p), matched) in targets.iter().zip(matches) {
            let Some((id, ratio, distance)) = matched else {
                continue;
            };
            if insertions[id].is_some_and(|(_, _, d)| d >= distance) {
                continue;
            }
            let e = &mesh.edges[id];
            let a = mesh.vertices[e.a].fitted;
            let b = mesh.vertices[e.b].fitted;
            if hypot(&[b.x - a.x, b.y - a.y]) < 0.12 {
                continue;
            }
            if insertions[id].is_none() {
                order.push(id);
            }
            insertions[id] = Some((*p, ratio.clamp(0.2, 0.8), distance));
        }
        if order.is_empty() {
            break;
        }
        let stable = stable.get_or_insert_with(|| Index::new(mesh, false, |_| true));
        let old = mesh.vertices.len();
        for id in order {
            let (point, ratio, _) = insertions[id].unwrap();
            mesh.split(id, point, ratio);
        }
        let mut changed = vec![false; mesh.vertices.len()];
        changed[old..].fill(true);
        constrain_indexed(mesh, Some(&changed), Some((stable, stable_count)), None)?;
    }
    Ok(())
}
