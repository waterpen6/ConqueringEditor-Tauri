use super::{mesh::{Mesh, Point}, Input};



pub fn smooth(mesh: &mut Mesh, image: &Input, step_x: f64, step_y: f64) -> Result<(), String> {
    
    
    let mut edge = 0;
    while edge < mesh.edges.len() {
        let e = &mesh.edges[edge];
        if e.children.is_none() && e.owners[0] >= 0 && e.owners[1] >= 0 {
            let (left, right) = (e.owners[0] as usize, e.owners[1] as usize);
            let coast = image.terrain[left] != image.terrain[right];
            if coast || image.region_by_area[left] == image.region_by_area[right] {
                let (a, b) = (mesh.vertices[e.a].fitted, mesh.vertices[e.b].fitted);
                if ((a.x - b.x) / step_x).hypot((a.y - b.y) / step_y) > if coast { 0.25 } else { 1.0 } {
                    mesh.split(edge, Point { x: (a.x + b.x) * 0.5, y: (a.y + b.y) * 0.5 }, 0.5);
                }
            }
        }
        edge += 1;
    }
    let movable: Vec<_> = mesh.vertices.iter().map(|v| v.degree == 2 && v.owner_count == 2
        && (image.region_by_area[v.owners[0]] == image.region_by_area[v.owners[1]]
        || image.terrain[v.owners[0]] != image.terrain[v.owners[1]])).collect();
    if !movable.iter().any(|&v| v) { return Ok(()); }
    let sources: Vec<_> = mesh.vertices.iter().map(|v| v.source).collect();
    
    
    for v in &mut mesh.vertices { v.source = v.fitted; }
    let mut visited = vec![false; mesh.vertices.len()];
    let mut trace = |start: usize, next: usize, mesh: &mut Mesh| {
        if !movable[next] || visited[next] { return; }
        let mut chain = vec![start];
        let (mut previous, mut current) = (start, next);
        while current != start {
            chain.push(current);
            if !movable[current] { break; }
            visited[current] = true;
            let v = &mesh.vertices[current];
            let next = if v.neighbors[0] == previous { v.neighbors[1] } else { v.neighbors[0] };
            previous = current;
            current = next;
        }
        let closed = current == start;
        if closed { visited[start] = true; }
        let points: Vec<_> = chain.iter().map(|&id| mesh.vertices[id].source).collect();
        for (&id, p) in chain.iter().zip(average(&points, closed, step_x, step_y)) {
            if movable[id] { mesh.vertices[id].fitted = p; }
        }
    };
    for id in 0..mesh.vertices.len() {
        if movable[id] { continue; }
        let neighbors = mesh.vertices[id].neighbors;
        for &next in &neighbors[..mesh.vertices[id].degree] { trace(id, next, mesh); }
    }
    for id in 0..mesh.vertices.len() {
        if movable[id] { trace(id, mesh.vertices[id].neighbors[0], mesh); }
    }
    let result = super::refine::constrain_generated(mesh, &movable);
    for (v, source) in mesh.vertices.iter_mut().zip(sources) { v.source = source; }
    result
}



fn average(points: &[Point], closed: bool, step_x: f64, step_y: f64) -> Vec<Point> {
    if points.len() < 3 { return points.to_vec(); }
    let origin = points[0];
    let mut path: Vec<_> = points.iter().map(|p| Point {
        x: (p.x-origin.x)/step_x, y: (p.y-origin.y)/step_y,
    }).collect();
    if closed { path.push(path[0]); }
    let mut distances = vec![0.0; path.len()];
    let mut sums = vec![Point::default(); path.len()];
    for i in 1..path.len() {
        let (a, b) = (path[i-1], path[i]);
        let length = (b.x-a.x).hypot(b.y-a.y);
        distances[i] = distances[i-1]+length;
        sums[i] = Point { x: sums[i-1].x+(a.x+b.x)*length/2.0,
            y: sums[i-1].y+(a.y+b.y)*length/2.0 };
    }
    let total = *distances.last().unwrap();
    if total == 0.0 { return points.to_vec(); }
    let integral = |position: f64| {
        let cycle = if closed { (position/total).floor() } else { 0.0 };
        let s = (position-cycle*total).clamp(0.0,total);
        let lo = distances.partition_point(|&d| d <= s).saturating_sub(1).min(path.len()-2);
        let hi = lo+1;
        let (a,b) = (path[lo],path[hi]);
        let length = s-distances[lo];
        let span = distances[hi]-distances[lo];
        let ratio = if span == 0.0 { 0.0 } else { length/span };
        Point { x: cycle*sums.last().unwrap().x+sums[lo].x+length*(a.x+(b.x-a.x)*ratio/2.0),
            y: cycle*sums.last().unwrap().y+sums[lo].y+length*(a.y+(b.y-a.y)*ratio/2.0) }
    };
    points.iter().enumerate().map(|(i, &original)| {
        let s = distances[i];
        let mut radius = 2.0f64.min(total/8.0);
        if !closed { radius = radius.min(s).min(total-s); }
        if radius < 1e-9 { return original; }
        let (a,b,p) = (integral(s-radius),integral(s+radius),path[i]);
        let (dx,dy) = ((b.x-a.x)/(2.0*radius)-p.x,(b.y-a.y)/(2.0*radius)-p.y);
        let ratio = (0.45/dx.hypot(dy).max(1e-12)).min(1.0);
        Point { x: origin.x+(p.x+dx*ratio)*step_x, y: origin.y+(p.y+dy*ratio)*step_y }
    }).collect()
}
