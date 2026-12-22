use std::collections::{BinaryHeap, HashSet};

#[derive(Clone, Copy)]
struct Candidate {
    score: f64,
    distance: f64,
    index: usize,
}
impl PartialEq for Candidate {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Candidate {}
impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.score
            .total_cmp(&other.score)
            .then(other.index.cmp(&self.index))
    }
}



pub fn select(
    candidates: &[(usize, bool, u32)],
    order: &[(i32, i32)],
    spacing: f64,
    cells: &[usize],
    count: usize,
    width: usize,
) -> Vec<usize> {
    let left = order.iter().map(|p| p.0).min().unwrap_or(0);
    let top = order.iter().map(|p| p.1).min().unwrap_or(0);
    let right = order.iter().map(|p| p.0).max().unwrap_or(0);
    let bottom = order.iter().map(|p| p.1).max().unwrap_or(0);
    let columns = (right - left + 1) as usize;
    let mut positions = vec![usize::MAX; columns * (bottom - top + 1) as usize];
    for (i, &(x, y)) in order.iter().enumerate() {
        positions[(y - top) as usize * columns + (x - left) as usize] = i;
    }
    let mut distances = vec![f64::INFINITY; candidates.len()];
    let mut chosen = vec![false; candidates.len()];
    let mut queue = BinaryHeap::new();
    let mut result = Vec::with_capacity(count);
    let mut next = candidates
        .iter()
        .enumerate()
        .max_by_key(|(_, value)| (value.1, std::cmp::Reverse(value.2)))
        .map(|(i, _)| i);
    let mut radius = f64::INFINITY;
    while result.len() < count {
        let Some(selected) = next else { break };
        chosen[selected] = true;
        let cell = candidates[selected].0;
        result.push(cell);
        let (x, y) = ((cell % width) as f64, (cell / width) as f64);
        let mut update = |i: usize| {
            if chosen[i] {
                return;
            }
            let (cell, core, priority) = candidates[i];
            let distance =
                ((cell % width) as f64 - x).powi(2) + ((cell / width) as f64 - y).powi(2);
            if distance >= distances[i] {
                return;
            }
            distances[i] = distance;
            if distance >= 9.0 {
                let score = distance
                    * (0.94 + (priority & 65535) as f64 / 65535.0 * 0.12)
                    * if core { 1.0 } else { 0.1 };
                queue.push(Candidate {
                    score,
                    distance,
                    index: i,
                });
            }
        };
        if !radius.is_finite() || (radius * 2.0 / spacing + 3.0).powi(2) > candidates.len() as f64 {
            for i in 0..candidates.len() {
                update(i);
            }
        } else {
            let x0 = (((x - radius) / spacing).floor() as i32).max(left);
            let x1 = (((x + radius) / spacing).floor() as i32).min(right);
            let y0 = (((y - radius) / spacing).floor() as i32).max(top);
            let y1 = (((y + radius) / spacing).floor() as i32).min(bottom);
            for by in y0..=y1 {
                for bx in x0..=x1 {
                    let i = positions[(by - top) as usize * columns + (bx - left) as usize];
                    if i != usize::MAX {
                        update(i);
                    }
                }
            }
        }
        next = None;
        while let Some(candidate) = queue.pop() {
            if !chosen[candidate.index] && distances[candidate.index] == candidate.distance {
                next = Some(candidate.index);
                radius = (candidate.score / 0.094).sqrt();
                break;
            }
        }
    }
    if result.len() < count {
        let selected: HashSet<_> = result.iter().copied().collect();
        for &cell in cells {
            if result.len() == count {
                break;
            }
            if !selected.contains(&cell) {
                result.push(cell);
            }
        }
    }
    result
}
