use super::mesh::{Edge, Face, Mesh, Point, Vertex};
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub struct Span {
    pub end: u32,
    pub id: i32,
}


pub fn build(rows: &[Vec<Span>], width: usize, count: usize) -> Result<Mesh, String> {
    let mut mesh = Mesh {
        vertices: Vec::new(),
        edges: Vec::new(),
        faces: (0..count)
            .map(|area| Face {
                area,
                rings: Vec::new(),
            })
            .collect(),
    };
    let mut vertices = HashMap::<u64, usize>::new();
    let mut incident: Vec<[usize; 4]> = Vec::new();
    let mut add = |x: usize, y: usize, direction: usize, right: i32, left: i32, length: usize| {
        if right == left {
            return;
        }
        let (ex, ey) = (
            x + usize::from(direction == 0) * length,
            y + usize::from(direction == 1) * length,
        );
        let mut get = |x: usize, y: usize| -> usize {
            *vertices
                .entry((y as u64) << 32 | x as u64)
                .or_insert_with(|| {
                    let id = mesh.vertices.len();
                    mesh.vertices.push(Vertex::new(Point {
                        x: x as f64,
                        y: y as f64,
                    }));
                    incident.push([usize::MAX; 4]);
                    id
                })
        };
        let (mut a, mut b) = (get(x, y), get(ex, ey));
        let mut owners = [right, left];
        if right < 0 {
            std::mem::swap(&mut a, &mut b);
            owners.swap(0, 1);
        }
        let edge = mesh.edges.len();
        mesh.edges.push(Edge {
            a,
            b,
            owners,
            children: None,
        });
        let d = if right < 0 { direction + 2 } else { direction };
        incident[a][d] = edge;
        incident[b][(d + 2) % 4] = edge;
        mesh.vertices[a].neighbor(b);
        mesh.vertices[b].neighbor(a);
        for owner in owners {
            if owner >= 0 {
                mesh.vertices[a].owner(owner as usize);
                mesh.vertices[b].owner(owner as usize);
            }
        }
    };
    let outside = [Span {
        end: width as u32,
        id: -1,
    }];
    for y in 0..=rows.len() {
        let top = if y == 0 {
            &outside[..]
        } else {
            &rows[y - 1][..]
        };
        let bottom = if y == rows.len() {
            &outside[..]
        } else {
            &rows[y][..]
        };
        let (mut a, mut b, mut x) = (0, 0, 0);
        while x < width {
            let end = top[a].end.min(bottom[b].end) as usize;
            if top[a].id != bottom[b].id {
                add(x, y, 0, bottom[b].id, top[a].id, end-x);
            }
            x = end;
            if top[a].end as usize == x {
                a += 1;
            }
            if bottom[b].end as usize == x {
                b += 1;
            }
        }
        if y == rows.len() {
            break;
        }
        let row = &rows[y];
        add(0, y, 1, -1, row[0].id, 1);
        for i in 0..row.len() {
            add(
                row[i].end as usize,
                y,
                1,
                row[i].id,
                row.get(i + 1).map_or(-1, |v| v.id),
                1,
            );
        }
    }
    let mut used = vec![[false; 2]; mesh.edges.len()];
    for first in 0..mesh.edges.len() {
        for side in 0..2 {
            let owner = mesh.edges[first].owners[side];
            if owner < 0 || used[first][side] {
                continue;
            }
            let (mut edge, mut side) = (first, side);
            let start = if side == 0 {
                mesh.edges[edge].a
            } else {
                mesh.edges[edge].b
            };
            let mut ring = Vec::new();
            loop {
                if used[edge][side] {
                    return Err("Source contour is not a closed face".into());
                }
                used[edge][side] = true;
                ring.push(if side == 0 {
                    edge as i32 + 1
                } else {
                    -(edge as i32 + 1)
                });
                let e = &mesh.edges[edge];
                let (from, to) = if side == 0 { (e.a, e.b) } else { (e.b, e.a) };
                if to == start {
                    break;
                }
                let a = mesh.vertices[from].source;
                let b = mesh.vertices[to].source;
                let d = if b.x > a.x {
                    0
                } else if b.y > a.y {
                    1
                } else if b.x < a.x {
                    2
                } else {
                    3
                };
                let mut next = None;
                for turn in [1, 0, 3, 2] {
                    let candidate = incident[to][(d + turn) % 4];
                    if candidate == usize::MAX {
                        continue;
                    }
                    let e = &mesh.edges[candidate];
                    let s = usize::from(e.a != to);
                    if e.owners[s] == owner && !used[candidate][s] {
                        next = Some((candidate, s));
                        break;
                    }
                }
                (edge, side) = next.ok_or("Source contour has a missing edge")?;
            }
            mesh.faces[owner as usize].rings.push(ring);
        }
    }
    if mesh.faces.iter().any(|f| f.rings.is_empty()) {
        return Err("Source region lost its contour".into());
    }
    
    
    for i in 0..mesh.vertices.len() {
        let v = &mesh.vertices[i];
        let p = v.source;
        let mut fitted = p;
        if v.degree == 2 && p.x > 0.0 && p.y > 0.0 && p.x < width as f64 && p.y < rows.len() as f64
        {
            let a = mesh.vertices[v.neighbors[0]].source;
            let b = mesh.vertices[v.neighbors[1]].source;
            if (a.x == p.x) != (b.x == p.x) {
                let direction = |delta: f64| if delta == 0.0 { 0.0 } else { delta.signum() };
                fitted = Point {
                    x: p.x + (direction(a.x-p.x) + direction(b.x-p.x)) * 0.25,
                    y: p.y + (direction(a.y-p.y) + direction(b.y-p.y)) * 0.25,
                };
            }
        }
        mesh.vertices[i].fitted = fitted;
    }
    Ok(mesh)
}
