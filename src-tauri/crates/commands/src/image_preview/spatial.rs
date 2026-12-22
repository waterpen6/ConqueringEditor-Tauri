use super::mesh::{Mesh, Point};

#[derive(Clone, Copy)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub right: f64,
    pub bottom: f64,
}
impl Bounds {
    pub fn points(points: &[Point]) -> Self {
        let mut b = Self {
            x: f64::INFINITY,
            y: f64::INFINITY,
            right: f64::NEG_INFINITY,
            bottom: f64::NEG_INFINITY,
        };
        for p in points {
            b.x = b.x.min(p.x);
            b.y = b.y.min(p.y);
            b.right = b.right.max(p.x);
            b.bottom = b.bottom.max(p.y);
        }
        b
    }
    pub fn around(p: Point, radius: f64) -> Self {
        Self {
            x: p.x - radius,
            y: p.y - radius,
            right: p.x + radius,
            bottom: p.y + radius,
        }
    }
    fn intersects(self, b: Self) -> bool {
        self.x <= b.right && self.right >= b.x && self.y <= b.bottom && self.bottom >= b.y
    }
}

pub struct Index {
    bounds: Vec<Bounds>,
    offsets: Vec<usize>,
    entries: Vec<usize>,
    seen: Vec<u32>,
    stamp: u32,
    x: f64,
    y: f64,
    columns: usize,
    rows: usize,
}
impl Index {
    pub fn traversal_ranks(&self, mesh: &Mesh, include: impl Fn(usize) -> bool) -> Vec<usize> {
        struct Node {
            bounds: Bounds,
            ids: Vec<usize>,
        }
        fn pack(mut nodes: Vec<Node>) -> Vec<Node> {
            let slices = (nodes.len().div_ceil(8) as f64).sqrt().ceil().max(1.0) as usize;
            let size = nodes.len().div_ceil(slices).max(1);
            nodes.sort_by(|a, b| {
                ((a.bounds.x + a.bounds.right) * 0.5)
                    .total_cmp(&((b.bounds.x + b.bounds.right) * 0.5))
            });
            let mut result = Vec::new();
            for slice in nodes.chunks_mut(size) {
                slice.sort_by(|a, b| {
                    ((a.bounds.y + a.bounds.bottom) * 0.5)
                        .total_cmp(&((b.bounds.y + b.bounds.bottom) * 0.5))
                });
                for group in slice.chunks(8) {
                    let points: Vec<_> = group
                        .iter()
                        .flat_map(|n| {
                            [
                                Point {
                                    x: n.bounds.x,
                                    y: n.bounds.y,
                                },
                                Point {
                                    x: n.bounds.right,
                                    y: n.bounds.bottom,
                                },
                            ]
                        })
                        .collect();
                    result.push(Node {
                        bounds: Bounds::points(&points),
                        ids: group
                            .iter()
                            .rev()
                            .flat_map(|n| n.ids.iter().copied())
                            .collect(),
                    });
                }
            }
            result
        }
        
        let nodes: Vec<_> = mesh
            .edges
            .iter()
            .enumerate()
            .filter(|(id, e)| e.children.is_none() && include(*id))
            .map(|(id, _)| Node {
                bounds: self.bounds[id],
                ids: vec![id],
            })
            .collect();
        let mut level = pack(nodes);
        for leaf in &mut level {
            leaf.ids.reverse();
        }
        while level.len() > 8 {
            level = pack(level);
        }
        let mut ranks = vec![usize::MAX; mesh.edges.len()];
        for (rank, id) in level
            .iter()
            .rev()
            .flat_map(|n| n.ids.iter().copied())
            .enumerate()
        {
            ranks[id] = rank;
        }
        ranks
    }
    pub fn new(mesh: &Mesh, motion: bool, include: impl Fn(usize) -> bool) -> Self {
        let mut bounds = vec![Bounds::around(Point::default(), 0.0); mesh.edges.len()];
        let mut all = Vec::new();
        for (id, e) in mesh.edges.iter().enumerate() {
            if e.children.is_some() || !include(id) {
                continue;
            }
            let a = &mesh.vertices[e.a];
            let b = &mesh.vertices[e.b];
            bounds[id] = if motion {
                Bounds::points(&[a.source, a.fitted, b.source, b.fitted])
            } else {
                Bounds::points(&[a.fitted, b.fitted])
            };
            all.push(Point {
                x: bounds[id].x,
                y: bounds[id].y,
            });
            all.push(Point {
                x: bounds[id].right,
                y: bounds[id].bottom,
            });
        }
        let extent = if all.is_empty() {
            Bounds::around(Point::default(), 0.0)
        } else {
            Bounds::points(&all)
        };
        let x = (extent.x / 8.0).floor() * 8.0;
        let y = (extent.y / 8.0).floor() * 8.0;
        let columns = ((extent.right - x) / 8.0).floor() as usize + 1;
        let rows = ((extent.bottom - y) / 8.0).floor() as usize + 1;
        let mut index = Self {
            bounds,
            offsets: vec![0; columns * rows + 1],
            entries: Vec::new(),
            seen: vec![0; mesh.edges.len()],
            stamp: 0,
            x,
            y,
            columns,
            rows,
        };
        for (id, e) in mesh.edges.iter().enumerate() {
            if e.children.is_some() || !include(id) {
                continue;
            }
            let (l, t, r, b) = index.range(index.bounds[id]);
            for row in t..=b {
                for col in l..=r {
                    index.offsets[row * columns + col + 1] += 1;
                }
            }
        }
        for i in 1..index.offsets.len() {
            index.offsets[i] += index.offsets[i - 1];
        }
        index.entries.resize(*index.offsets.last().unwrap(), 0);
        let mut cursors = index.offsets.clone();
        for (id, e) in mesh.edges.iter().enumerate() {
            if e.children.is_some() || !include(id) {
                continue;
            }
            let (l, t, r, b) = index.range(index.bounds[id]);
            for row in t..=b {
                for col in l..=r {
                    let cell = row * columns + col;
                    index.entries[cursors[cell]] = id;
                    cursors[cell] += 1;
                }
            }
        }
        index
    }
    fn range(&self, b: Bounds) -> (usize, usize, usize, usize) {
        (
            ((b.x - self.x) / 8.0)
                .floor()
                .clamp(0.0, (self.columns - 1) as f64) as usize,
            ((b.y - self.y) / 8.0)
                .floor()
                .clamp(0.0, (self.rows - 1) as f64) as usize,
            ((b.right - self.x) / 8.0)
                .floor()
                .clamp(0.0, (self.columns - 1) as f64) as usize,
            ((b.bottom - self.y) / 8.0)
                .floor()
                .clamp(0.0, (self.rows - 1) as f64) as usize,
        )
    }
    pub fn query(&mut self, b: Bounds, out: &mut Vec<usize>) {
        out.clear();
        self.stamp += 1;
        if self.stamp == u32::MAX {
            self.seen.fill(0);
            self.stamp = 1;
        }
        let (l, t, r, bottom) = self.range(b);
        for row in t..=bottom {
            for col in l..=r {
                let cell = row * self.columns + col;
                for &id in &self.entries[self.offsets[cell]..self.offsets[cell + 1]] {
                    if self.seen[id] == self.stamp {
                        continue;
                    }
                    self.seen[id] = self.stamp;
                    if self.bounds[id].intersects(b) {
                        out.push(id);
                    }
                }
            }
        }
    }

    pub fn visit(&self, b: Bounds, mut visitor: impl FnMut(usize) -> bool) {
        let (l, t, r, bottom) = self.range(b);
        for row in t..=bottom {
            for col in l..=r {
                let cell = row * self.columns + col;
                for &id in &self.entries[self.offsets[cell]..self.offsets[cell + 1]] {
                    if self.bounds[id].intersects(b) && !visitor(id) {
                        return;
                    }
                }
            }
        }
    }
}
