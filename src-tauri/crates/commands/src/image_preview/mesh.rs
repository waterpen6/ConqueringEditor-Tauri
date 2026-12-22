use super::Input;
use std::collections::HashMap;

#[derive(Clone, Copy, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

pub struct Vertex {
    pub source: Point,
    pub fitted: Point,
    pub neighbors: [usize; 4],
    pub degree: usize,
    pub owners: [usize; 4],
    pub owner_count: usize,
}

impl Vertex {
    pub fn new(point: Point) -> Self {
        Self {
            source: point,
            fitted: point,
            neighbors: [0; 4],
            degree: 0,
            owners: [0; 4],
            owner_count: 0,
        }
    }
    pub fn neighbor(&mut self, key: usize) {
        if !self.neighbors[..self.degree].contains(&key) {
            self.neighbors[self.degree] = key;
            self.degree += 1;
        }
    }
    pub fn owner(&mut self, key: usize) {
        if !self.owners[..self.owner_count].contains(&key) {
            self.owners[self.owner_count] = key;
            self.owner_count += 1;
        }
    }
    pub fn replace_neighbor(&mut self, old: usize, new: usize) {
        let at = self.neighbors[..self.degree]
            .iter()
            .position(|&n| n == old)
            .expect("incident edge");
        for i in at + 1..self.degree {
            self.neighbors[i - 1] = self.neighbors[i];
        }
        self.neighbors[self.degree - 1] = new;
    }
}

#[derive(Clone)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    pub owners: [i32; 2],
    pub children: Option<[usize; 2]>,
}
pub struct Face {
    pub area: usize,
    pub rings: Vec<Vec<i32>>,
}
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub edges: Vec<Edge>,
    pub faces: Vec<Face>,
}

impl Mesh {
    pub fn new(image: &Input) -> Self {
        let (w, h) = (image.width, image.height);
        let mut remaining = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                let c = y * w + x;
                let id = image.ids[c];
                if id < 0 {
                    continue;
                }
                remaining[c] = u8::from(y == 0 || image.ids[c - w] != id)
                    | (u8::from(x + 1 == w || image.ids[c + 1] != id) << 1)
                    | (u8::from(y + 1 == h || image.ids[c + w] != id) << 2)
                    | (u8::from(x == 0 || image.ids[c - 1] != id) << 3);
            }
        }
        let mut rings: Vec<Vec<Vec<usize>>> = vec![Vec::new(); image.area_fills.len()];
        for first in 0..remaining.len() {
            if remaining[first] == 0 {
                continue;
            }
            let owner = image.ids[first];
            for first_side in 0..4 {
                if remaining[first] & (1 << first_side) == 0 {
                    continue;
                }
                let (mut cell, mut side) = (first, first_side);
                let mut points = Vec::new();
                let start_x = first % w + usize::from(first_side == 1 || first_side == 2);
                let start_y = first / w + usize::from(first_side >= 2);
                loop {
                    remaining[cell] &= !(1 << side);
                    let (x, y) = (cell % w, cell / w);
                    let sx = x + usize::from(side == 1 || side == 2);
                    let sy = y + usize::from(side >= 2);
                    points.push(sy * (w + 1) + sx);
                    let ex = x + usize::from(side < 2);
                    let ey = y + usize::from(side == 1 || side == 2);
                    if ex == start_x && ey == start_y {
                        break;
                    }
                    let mut next = None;
                    for turn in [1, 0, 3, 2] {
                        let d = (side + turn) & 3;
                        let cx = ex as isize - isize::from(d == 1 || d == 2);
                        let cy = ey as isize - isize::from(d >= 2);
                        if cx < 0 || cy < 0 || cx >= w as isize || cy >= h as isize {
                            continue;
                        }
                        let c = cy as usize * w + cx as usize;
                        if image.ids[c] == owner && remaining[c] & (1 << d) != 0 {
                            next = Some((c, d));
                            break;
                        }
                    }
                    let n = next.expect("closed raster face");
                    cell = n.0;
                    side = n.1;
                }
                rings[owner as usize].push(points);
            }
        }
        let mut mesh = Self {
            vertices: Vec::new(),
            edges: Vec::new(),
            faces: Vec::new(),
        };
        let mut slots = vec![usize::MAX; (w + 1) * (h + 1)];
        let mut edge_slots = vec![usize::MAX; slots.len() * 2];
        for (area, loops) in rings.into_iter().enumerate() {
            let mut face = Face {
                area,
                rings: Vec::new(),
            };
            for points in loops {
                let mut ring = Vec::with_capacity(points.len());
                for i in 0..points.len() {
                    let ak = points[i];
                    let bk = points[(i + 1) % points.len()];
                    for &key in &[ak, bk] {
                        if slots[key] == usize::MAX {
                            slots[key] = mesh.vertices.len();
                            mesh.vertices.push(Vertex::new(Point {
                                x: (key % (w + 1)) as f64,
                                y: (key / (w + 1)) as f64,
                            }));
                        }
                    }
                    let (a, b) = (slots[ak], slots[bk]);
                    mesh.vertices[a].neighbor(b);
                    mesh.vertices[a].owner(area);
                    mesh.vertices[b].neighbor(a);
                    mesh.vertices[b].owner(area);
                    let key = ak.min(bk) * 2 + usize::from(ak.abs_diff(bk) > 1);
                    let edge = if edge_slots[key] != usize::MAX {
                        let e = edge_slots[key];
                        mesh.edges[e].owners[1] = area as i32;
                        e
                    } else {
                        let e = mesh.edges.len();
                        edge_slots[key] = e;
                        mesh.edges.push(Edge {
                            a,
                            b,
                            owners: [area as i32, -1],
                            children: None,
                        });
                        e
                    };
                    ring.push(if mesh.edges[edge].a == a {
                        edge as i32 + 1
                    } else {
                        -(edge as i32 + 1)
                    });
                }
                face.rings.push(ring);
            }
            mesh.faces.push(face);
        }
        mesh
    }

    pub fn fit(&mut self, image: &Input) {
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let chunk = self.vertices.len().div_ceil(workers).max(1);
        let mesh = &*self;
        let fitted = std::thread::scope(|scope| {
            let jobs: Vec<_> = (0..mesh.vertices.len())
                .step_by(chunk)
                .map(|start| {
                    scope.spawn(move || {
                        mesh.fit_range(image, start, (start + chunk).min(mesh.vertices.len()))
                    })
                })
                .collect();
            jobs.into_iter()
                .flat_map(|job| job.join().expect("contour fitting worker"))
                .collect::<Vec<_>>()
        });
        for (v, point) in self.vertices.iter_mut().zip(fitted) {
            v.fitted = point;
        }
    }

    fn fit_range(&self, image: &Input, start: usize, end: usize) -> Vec<Point> {
        let mut fitted: Vec<_> = self.vertices[start..end].iter().map(|v| v.source).collect();
        let mut weights = [0.0; 21];
        for id in start..end {
            let v = &self.vertices[id];
            let p = v.source;
            if p.x == 0.0 || p.y == 0.0 || p.x == image.width as f64 || p.y == image.height as f64 {
                continue;
            }
            let first = image.fills[image.area_fills[v.owners[0]]];
            let second =
                image.fills[image.area_fills[v.owners[if v.owner_count > 1 { 1 } else { 0 }]]];
            if v.degree != 2 {
                
                
                if (0..v.owner_count).any(|a| {
                    (a + 1..v.owner_count).any(|b| {
                        image.region_by_area[v.owners[a]] == image.region_by_area[v.owners[b]]
                    })
                }) {
                    continue;
                }
                let (mut sum, mut sx, mut sy) = (0.0, 0.0, 0.0);
                for dy in -4..=4 {
                    for dx in -4..=4 {
                        let x = p.x + dx as f64 * 0.25;
                        let y = p.y + dy as f64 * 0.25;
                        let weight = (energy(image, x, y, first, second) - 8.0).max(0.0).powi(2)
                            * (-((dx * dx + dy * dy) as f64) / 16.0).exp();
                        sum += weight;
                        sx += x * weight;
                        sy += y * weight;
                    }
                }
                if sum > 0.0 {
                    fitted[id - start] = Point {
                        x: sx / sum,
                        y: sy / sum,
                    };
                }
                continue;
            }
            let a = self.vertices[v.neighbors[0]].source;
            let b = self.vertices[v.neighbors[1]].source;
            let origin = Point {
                x: p.x * 0.5 + (a.x + b.x) * 0.25,
                y: p.y * 0.5 + (a.y + b.y) * 0.25,
            };
            if v.owner_count < 2 {
                fitted[id - start] = origin;
                continue;
            }
            if image.region_by_area[v.owners[0]] == image.region_by_area[v.owners[1]] {
                fitted[id - start] = origin;
                continue;
            }
            let extend = |start: usize| {
                let (mut previous, mut current) = (id, start);
                for _ in 0..2 {
                    let n = &self.vertices[current];
                    if n.degree != 2 {
                        break;
                    }
                    let next = if n.neighbors[0] != previous {
                        n.neighbors[0]
                    } else {
                        n.neighbors[1]
                    };
                    previous = current;
                    current = next;
                }
                self.vertices[current].source
            };
            let a = extend(v.neighbors[0]);
            let b = extend(v.neighbors[1]);
            let length = hypot(&[b.x - a.x, b.y - a.y]);
            if length == 0.0 {
                continue;
            }
            let (nx, ny) = (-(b.y - a.y) / length, (b.x - a.x) / length);
            let (mut peak, mut best) = (0.0, f64::NEG_INFINITY);
            for step in -10i32..=10 {
                let offset = step as f64 * 0.25;
                let x = origin.x + nx * offset;
                let y = origin.y + ny * offset;
                let weight = (energy(image, x, y, first, second) * 2.0
                    + energy(image, x + ny * 0.75, y - nx * 0.75, first, second)
                    + energy(image, x - ny * 0.75, y + nx * 0.75, first, second))
                    / 4.0;
                weights[(step + 10) as usize] = weight;
                let score = weight - offset.abs() * 0.8;
                if score > best {
                    best = score;
                    peak = offset;
                }
            }
            let (mut total, mut moment) = (0.0, 0.0);
            for step in -10i32..=10 {
                let offset = step as f64 * 0.25;
                if (offset - peak).abs() > 0.6 {
                    continue;
                }
                let weight = (weights[(step + 10) as usize] - 3.0).max(0.0).powi(2);
                total += weight;
                moment += offset * weight;
            }
            let offset = if total > 0.0 { moment / total } else { 0.0 };
            fitted[id - start] = Point {
                x: origin.x + nx * offset,
                y: origin.y + ny * offset,
            };
        }
        fitted
    }

    pub fn split(&mut self, edge: usize, point: Point, ratio: f64) -> usize {
        let e = self.edges[edge].clone();
        let a = self.vertices[e.a].fitted;
        let b = self.vertices[e.b].fitted;
        let mut vertex = Vertex::new(Point {
            x: a.x + (b.x - a.x) * ratio,
            y: a.y + (b.y - a.y) * ratio,
        });
        vertex.fitted = point;
        vertex.neighbor(e.a);
        vertex.neighbor(e.b);
        vertex.owner(e.owners[0] as usize);
        vertex.owner(e.owners[1] as usize);
        let key = self.vertices.len();
        self.vertices.push(vertex);
        self.vertices[e.a].replace_neighbor(e.b, key);
        self.vertices[e.b].replace_neighbor(e.a, key);
        let next = self.edges.len();
        self.edges[edge].children = Some([next, next + 1]);
        self.edges.push(Edge {
            b: key,
            children: None,
            ..e.clone()
        });
        self.edges.push(Edge {
            a: key,
            children: None,
            ..e
        });
        key
    }

    fn face_points(&self, edge: i32, output: &mut Vec<usize>) {
        let e = &self.edges[(edge.unsigned_abs() - 1) as usize];
        if let Some(children) = e.children {
            if edge > 0 {
                self.face_points(children[0] as i32 + 1, output);
                self.face_points(children[1] as i32 + 1, output);
            } else {
                self.face_points(-(children[1] as i32 + 1), output);
                self.face_points(-(children[0] as i32 + 1), output);
            }
        } else {
            output.push(if edge > 0 { e.a } else { e.b });
        }
    }

    pub fn encode(&self, image: &Input) -> Vec<u8> {
        self.encode_sampled(image, |x,y| {
            let id = image.ids[y * image.width + x];
            (id >= 0).then(|| image.terrain[id as usize] == 1)
        })
    }

    pub fn encode_sampled(&self, image: &Input, sample: impl Fn(usize,usize)->Option<bool>) -> Vec<u8> {
        let retain: Vec<_> = self
            .vertices
            .iter()
            .map(|v| {
                if v.degree != 2 {
                    return true;
                }
                let a = self.vertices[v.neighbors[0]].fitted;
                let b = self.vertices[v.neighbors[1]].fitted;
                let p = v.fitted;
                let (ax, ay, bx, by) = (p.x - a.x, p.y - a.y, b.x - p.x, b.y - p.y);
                (ax * by - ay * bx).abs() > 1e-12 || ax * bx + ay * by < 0.0
            })
            .collect();
        let mut groups: Vec<([i32; 2], Vec<usize>)> = Vec::new();
        let mut group_ids = HashMap::new();
        for (id, edge) in self.edges.iter().enumerate() {
            if edge.children.is_some() {
                continue;
            }
            let (a, b) = (self.vertices[edge.a].source, self.vertices[edge.b].source);
            if edge.owners[1] < 0
                && (a.x == b.x && (a.x == 0.0 || a.x == image.width as f64)
                    || a.y == b.y && (a.y == 0.0 || a.y == image.height as f64))
            {
                continue;
            }
            let mut owners = edge.owners;
            owners.sort();
            let group = *group_ids.entry(owners).or_insert_with(|| {
                let i = groups.len();
                groups.push((owners, Vec::new()));
                i
            });
            groups[group].1.push(id);
        }
        let mut lines: Vec<([i32; 2], bool, Vec<usize>)> = Vec::new();
        let mut used = vec![false; self.edges.len()];
        let mut incident = vec![[usize::MAX; 4]; self.vertices.len()];
        let mut degrees = vec![0usize; self.vertices.len()];
        for (_, group) in &groups {
            for &id in group {
                let e = &self.edges[id];
                for v in [e.a, e.b] {
                    incident[v][degrees[v]] = id;
                    degrees[v] += 1;
                }
            }
        }
        for (owners, group) in groups {
            let matches = |id: usize| {
                let mut pair = self.edges[id].owners;
                pair.sort();
                pair == owners
            };
            let mut trace = |mut edge: usize, start: usize| {
                if used[edge] {
                    return;
                }
                let mut points = vec![start];
                let mut current = start;
                while !used[edge] {
                    used[edge] = true;
                    let e = &self.edges[edge];
                    current = if e.a == current { e.b } else { e.a };
                    points.push(current);
                    if current == start || self.vertices[current].degree != 2 {
                        break;
                    }
                    let next = incident[current][..degrees[current]]
                        .iter()
                        .copied()
                        .find(|&n| !used[n] && matches(n));
                    if let Some(n) = next {
                        edge = n;
                    } else {
                        break;
                    }
                }
                let closed = current == start;
                if closed {
                    points.pop();
                }
                let count = points.len();
                points = points
                    .into_iter()
                    .enumerate()
                    .filter_map(|(i, id)| {
                        (retain[id] || !closed && (i == 0 || i + 1 == count)).then_some(id)
                    })
                    .collect();
                lines.push((owners, closed, points));
            };
            
            for &id in &group {
                let e = &self.edges[id];
                if self.vertices[e.a].degree != 2
                    || incident[e.a][..degrees[e.a]]
                        .iter()
                        .filter(|&&n| matches(n))
                        .count()
                        != 2
                {
                    trace(id, e.a);
                } else if self.vertices[e.b].degree != 2
                    || incident[e.b][..degrees[e.b]]
                        .iter()
                        .filter(|&&n| matches(n))
                        .count()
                        != 2
                {
                    trace(id, e.b);
                }
            }
            for &id in &group {
                trace(id, self.edges[id].a);
            }
        }
        lines.retain(|(_, _, points)| points.len() >= 2);
        let mut bytes = Vec::new();
        put_u32(&mut bytes, 0x34525057);
        put_u32(&mut bytes, lines.len() as u32);
        put_u32(&mut bytes, self.faces.len() as u32);
        let mut vertex_ids = vec![u32::MAX; self.vertices.len()];
        let mut vertex_count = 0;
        for (id, &keep) in retain.iter().enumerate() {
            if keep {
                vertex_ids[id] = vertex_count;
                vertex_count += 1;
            }
        }
        put_u32(&mut bytes, vertex_count);
        for (id, &keep) in retain.iter().enumerate() {
            if keep {
                self.write_point(&mut bytes, id, image.scale, image.scale_y);
            }
        }
        let mut render: [Vec<f32>; 4] = std::array::from_fn(|_| Vec::new());
        for (owners, closed, mut points) in lines {
            put_u32(&mut bytes, owners[0] as u32);
            put_u32(&mut bytes, owners[1] as u32);
            put_u32(&mut bytes, u32::from(closed));
            put_u32(&mut bytes, points.len() as u32);
            let mut bounds = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for &id in &points {
                let p = self.vertices[id].fitted;
                bounds[0] = bounds[0].min(p.x * image.scale);
                bounds[1] = bounds[1].min(p.y * image.scale_y);
                bounds[2] = bounds[2].max(p.x * image.scale);
                bounds[3] = bounds[3].max(p.y * image.scale_y);
            }
            for value in [
                bounds[0],
                bounds[1],
                bounds[2] - bounds[0],
                bounds[3] - bounds[1],
            ] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            for &point in &points {
                put_u32(&mut bytes, vertex_ids[point]);
            }
            let land = |id: i32| id >= 0 && image.terrain[id as usize] == 1;
            let kind = if land(owners[0]) != land(owners[1]) {
                0
            } else if land(owners[0]) {
                1
            } else {
                2
            };
            if kind == 0 && !self.positive_normal_is_land(&points, closed, image, &sample) {
                points.reverse();
            }
            self.instances(
                &points,
                closed,
                image.scale,
                image.scale_y,
                &mut render[kind],
            );
        }
        for face in &self.faces {
            put_u32(&mut bytes, face.area as u32);
            put_u32(&mut bytes, face.rings.len() as u32);
            for ring in &face.rings {
                let mut points = Vec::new();
                for &edge in ring {
                    self.face_points(edge, &mut points);
                }
                points.retain(|&id| retain[id]);
                put_u32(&mut bytes, points.len() as u32);
                for point in points {
                    put_u32(&mut bytes, vertex_ids[point]);
                }
            }
        }
        let mut directed: Vec<(usize, usize, usize)> = Vec::new();
        let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); self.vertices.len()];
        for e in &self.edges {
            if e.children.is_some() {
                continue;
            }
            let a = image.terrain[e.owners[0] as usize] == 1;
            let b = e.owners[1] >= 0 && image.terrain[e.owners[1] as usize] == 1;
            if a == b {
                continue;
            }
            let (start, end, owner) = if a {
                (e.a, e.b, e.owners[0] as usize)
            } else {
                (e.b, e.a, e.owners[1] as usize)
            };
            outgoing[start].push(directed.len());
            directed.push((start, end, owner));
        }
        let mut seen = vec![false; directed.len()];
        for first in 0..directed.len() {
            if seen[first] {
                continue;
            }
            let start = directed[first].0;
            let mut current = first;
            let mut points = Vec::new();
            loop {
                if seen[current] {
                    break;
                }
                seen[current] = true;
                let (a, b, owner) = directed[current];
                points.push(a);
                if b == start {
                    break;
                }
                let next = outgoing[b]
                    .iter()
                    .copied()
                    .find(|&n| !seen[n] && directed[n].2 == owner)
                    .or_else(|| outgoing[b].iter().copied().find(|&n| !seen[n]))
                    .expect("closed terrain contour");
                current = next;
            }
            points.retain(|&id| retain[id]);
            self.instances(&points, true, image.scale, image.scale_y, &mut render[3]);
        }
        for array in render {
            put_u32(&mut bytes, array.len() as u32);
            for n in array {
                bytes.extend_from_slice(&n.to_le_bytes());
            }
        }
        bytes
    }

    fn instances(
        &self,
        points: &[usize],
        closed: bool,
        scale: f64,
        scale_y: f64,
        output: &mut Vec<f32>,
    ) {
        if points.len() < 2 {
            return;
        }
        let count = if closed {
            points.len()
        } else {
            points.len() - 1
        };
        let mut distance = 0.0;
        for i in 0..count {
            let a = self.vertices[points[i]].fitted;
            let b = self.vertices[points[(i + 1) % points.len()]].fitted;
            let flags = if closed {
                0
            } else {
                u8::from(i == 0) | (u8::from(i + 1 == count) << 1)
            };
            output.extend_from_slice(&[
                (a.x * scale) as f32,
                (a.y * scale_y) as f32,
                (b.x * scale) as f32,
                (b.y * scale_y) as f32,
                distance as f32,
                flags as f32,
            ]);
            distance += hypot(&[(b.x - a.x) * scale, (b.y - a.y) * scale_y]);
        }
    }

    fn positive_normal_is_land(&self, points: &[usize], closed: bool, image: &Input, pixel: &impl Fn(usize,usize)->Option<bool>) -> bool {
        let sample = |x: f64, y: f64| {
            if x < 0.0 || y < 0.0 || x >= image.width as f64 || y >= image.height as f64 {
                return None;
            }
            pixel(x.floor() as usize,y.floor() as usize)
        };
        for i in 0..if closed {
            points.len()
        } else {
            points.len().saturating_sub(1)
        } {
            let a = self.vertices[points[i]].fitted;
            let b = self.vertices[points[(i + 1) % points.len()]].fitted;
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let length = hypot(&[dx, dy]);
            if length <= 1e-6 {
                continue;
            }
            let x = (a.x + b.x) * 0.5;
            let y = (a.y + b.y) * 0.5;
            for distance in [0.25, 0.5, 0.75] {
                if let (Some(positive), Some(negative)) = (
                    sample(x - dy / length * distance, y + dx / length * distance),
                    sample(x + dy / length * distance, y - dx / length * distance),
                ) {
                    if positive != negative {
                        return positive;
                    }
                }
            }
        }
        true
    }

    fn write_point(&self, bytes: &mut Vec<u8>, id: usize, scale: f64, scale_y: f64) {
        let p = self.vertices[id].fitted;
        bytes.extend_from_slice(&(p.x * scale).to_le_bytes());
        bytes.extend_from_slice(&(p.y * scale_y).to_le_bytes());
    }
}

pub fn put_u32(bytes: &mut Vec<u8>, n: u32) {
    bytes.extend_from_slice(&n.to_le_bytes());
}

fn energy(image: &Input, x: f64, y: f64, a: [f64; 3], b: [f64; 3]) -> f64 {
    let x = (x - 0.5).clamp(0.0, (image.width - 1) as f64);
    let y = (y - 0.5).clamp(0.0, (image.height - 1) as f64);
    let (ix, iy) = (x as usize, y as usize);
    let (fx, fy) = (x - ix as f64, y - iy as f64);
    let mut rgb = [0.0; 3];
    for dy in 0..2 {
        for dx in 0..2 {
            let offset = ((iy + dy).min(image.height - 1) * image.width
                + (ix + dx).min(image.width - 1))
                * 4;
            let weight = if dx == 1 { fx } else { 1.0 - fx } * if dy == 1 { fy } else { 1.0 - fy };
            for c in 0..3 {
                rgb[c] += image.rgba[offset + c] as f64 * weight;
            }
        }
    }
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let length = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let ratio = if length < 1.0 {
        0.0
    } else {
        ((rgb[0] - a[0]) * d[0] + (rgb[1] - a[1]) * d[1] + (rgb[2] - a[2]) * d[2]) / length
    }
    .clamp(0.0, 1.0);
    let v = [
        rgb[0] - a[0] - ratio * d[0],
        rgb[1] - a[1] - ratio * d[1],
        rgb[2] - a[2] - ratio * d[2],
    ];
    hypot(&v)
}

pub fn hypot(values: &[f64]) -> f64 {
    let maximum = values.iter().fold(0f64, |m, n| m.max(n.abs()));
    if maximum == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0, 0.0);
    for &value in values {
        let n = value.abs() / maximum;
        let summand = n * n - compensation;
        let next = sum + summand;
        compensation = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * maximum
}
