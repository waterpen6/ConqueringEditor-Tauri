use super::{span_mesh::Span, Input};
use std::{cmp::Reverse, collections::BinaryHeap};

struct Gap {
    row: usize,
    span: usize,
    left: usize,
    right: usize,
    group: usize,
    distance: u64,
    owner: i32,
}

#[derive(Default)]
pub struct CoastalOwnership {
    gaps: Vec<Gap>,
}

impl CoastalOwnership {
    pub fn reserve(&mut self, row: usize, span: usize, left: usize, right: usize, group: usize) -> Result<i32, String> {
        let index = i32::try_from(self.gaps.len()).map_err(|_| "Source coastline exceeds span capacity")?;
        let marker = index.checked_add(2).and_then(i32::checked_neg).ok_or("Source coastline exceeds span capacity")?;
        self.gaps.push(Gap { row, span, left, right, group, distance: u64::MAX, owner: -1 });
        Ok(marker)
    }

    pub fn complete(mut self, rows: &mut [Vec<Span>], image: &Input, owner_groups: &[usize], width: usize, wrap: bool) -> Result<(), String> {
        
        
        
        let mut pending = BinaryHeap::new();
        for (index, gap) in self.gaps.iter_mut().enumerate() {
            let mut best = (u64::MAX, -1);
            visit_neighbors(gap, rows, width, wrap, |span, left, right, vertical| {
                if span.id >= 0 && owner_groups[span.id as usize] == gap.group {
                    let center = (gap.left + gap.right) as i64;
                    let distance = point_interval_distance(center, left, right, width, wrap) + u64::from(vertical) * 2;
                    if (distance, span.id) < best { best = (distance, span.id); }
                }
            });
            if best.1 >= 0 {
                (gap.distance, gap.owner) = best;
                pending.push(Reverse((best.0, best.1, index)));
            }
        }
        while let Some(Reverse((distance, owner, index))) = pending.pop() {
            let gap = &self.gaps[index];
            if (gap.distance, gap.owner) != (distance, owner) { continue; }
            let (center, group) = (gap.left + gap.right, gap.group);
            let mut neighbors = Vec::new();
            visit_neighbors(gap, rows, width, wrap, |span, _, _, vertical| {
                if span.id < -1 { neighbors.push(((-2 - span.id) as usize, vertical)); }
            });
            for (other, vertical) in neighbors {
                let next = &mut self.gaps[other];
                if next.group != group || other == index { continue; }
                let mut dx = center.abs_diff(next.left + next.right);
                if wrap { dx = dx.min(width * 2 - dx); }
                let candidate = (distance + dx as u64 + u64::from(vertical) * 2, owner);
                if candidate < (next.distance, next.owner) {
                    (next.distance, next.owner) = candidate;
                    pending.push(Reverse((candidate.0, owner, other)));
                }
            }
        }
        
        
        for first in 0..self.gaps.len() {
            if self.gaps[first].owner >= 0 { continue; }
            let gap = &self.gaps[first];
            let owner = nearest_owner(image, owner_groups, gap.group,
                (gap.left + gap.right) as f64 / 2.0, gap.row as f64 + 0.5, width, rows.len(), wrap)?;
            self.gaps[first].owner = owner;
            let mut queue = vec![first];
            while let Some(index) = queue.pop() {
                let gap = &self.gaps[index];
                let group = gap.group;
                let mut neighbors = Vec::new();
                visit_neighbors(gap, rows, width, wrap, |span, _, _, _| {
                    if span.id < -1 { neighbors.push((-2 - span.id) as usize); }
                });
                for other in neighbors {
                    if self.gaps[other].owner < 0 && self.gaps[other].group == group {
                        self.gaps[other].owner = owner;
                        queue.push(other);
                    }
                }
            }
        }
        for gap in self.gaps {
            if gap.owner < 0 || owner_groups[gap.owner as usize] != gap.group {
                return Err("Source coastline ownership crossed a locked region".into());
            }
            rows[gap.row][gap.span].id = gap.owner;
        }
        for row in rows {
            let mut used = 0;
            for index in 0..row.len() {
                let span = row[index];
                if span.id < -1 { return Err("Source coastline has unresolved ownership".into()); }
                if used > 0 && row[used-1].id == span.id { row[used-1].end = span.end; }
                else { row[used] = span; used += 1; }
            }
            row.truncate(used);
        }
        Ok(())
    }
}

fn point_interval_distance(center: i64, left: usize, right: usize, width: usize, wrap: bool) -> u64 {
    let distance = |point: i64| point.abs_diff(point.clamp(left as i64 * 2 + 1, right as i64 * 2 - 1));
    let direct = distance(center);
    if wrap { direct.min(distance(center-width as i64*2)).min(distance(center+width as i64*2)) } else { direct }
}

fn visit_neighbors(gap: &Gap, rows: &[Vec<Span>], width: usize, wrap: bool,
    mut visit: impl FnMut(Span, usize, usize, bool)) {
    let row = &rows[gap.row];
    let mut horizontal = |index: usize| {
        let left = if index == 0 { 0 } else { row[index-1].end as usize };
        visit(row[index], left, row[index].end as usize, false);
    };
    if gap.span > 0 { horizontal(gap.span-1); }
    else if wrap && gap.left == 0 { horizontal(row.len()-1); }
    if gap.span+1 < row.len() { horizontal(gap.span+1); }
    else if wrap && gap.right == width { horizontal(0); }
    for y in [gap.row.checked_sub(1), (gap.row+1 < rows.len()).then_some(gap.row+1)].into_iter().flatten() {
        let adjacent = &rows[y];
        let mut index = adjacent.partition_point(|span| span.end as usize <= gap.left);
        while index < adjacent.len() {
            let left = if index == 0 { 0 } else { adjacent[index-1].end as usize };
            if left >= gap.right { break; }
            visit(adjacent[index], left, adjacent[index].end as usize, true);
            index += 1;
        }
    }
}

fn nearest_owner(image: &Input, groups: &[usize], group: usize, x: f64, y: f64,
    width: usize, height: usize, wrap: bool) -> Result<i32, String> {
    let (step_x, step_y) = (width as f64/image.width as f64, height as f64/image.height as f64);
    let (cx, cy) = ((x/step_x).floor() as isize, (y/step_y).floor() as isize);
    let mut best = (f64::INFINITY, -1);
    for radius in 0..=image.width.max(image.height) as isize {
        let mut sample = |gx: isize, gy: isize| {
            if gy < 0 || gy >= image.height as isize || !wrap && (gx < 0 || gx >= image.width as isize) { return; }
            let gx = gx.rem_euclid(image.width as isize) as usize;
            let id = image.ids[gy as usize*image.width+gx] as i32;
            if id < 0 || groups[id as usize] != group { return; }
            let mut dx = ((gx as f64+0.5)*step_x-x).abs();
            if wrap { dx = dx.min(width as f64-dx); }
            let distance = dx*dx+((gy as f64+0.5)*step_y-y).powi(2);
            if (distance,id) < best { best = (distance,id); }
        };
        for gx in cx-radius..=cx+radius {
            sample(gx,cy-radius);
            if radius > 0 { sample(gx,cy+radius); }
        }
        for gy in cy-radius+1..cy+radius {
            sample(cx-radius,gy);
            if radius > 0 { sample(cx+radius,gy); }
        }
        if best.1 >= 0 && ((radius as f64-0.5).max(0.0)*step_x.min(step_y)).powi(2) >= best.0 { return Ok(best.1); }
    }
    if best.1 >= 0 { Ok(best.1) } else { Err("Source region has no legal sampled owner".into()) }
}
