use super::{
    png_decode,
    span_mesh::{self, Span},
    Input,
};
use std::{
    collections::HashMap,
    io::{Read, Write},
};

#[derive(Clone, Copy)]
struct ColorSpan {
    end: u32,
    color: u32,
}
#[derive(Clone, Copy)]
struct RegionSpan {
    end: u32,
    region: usize,
}
struct Region {
    parent: usize,
    size: usize,
    fill: usize,
    x: usize,
    y: usize,
}
const NONE: usize = usize::MAX;

fn root(regions: &mut [Region], mut id: usize) -> usize {
    let first = id;
    while regions[id].parent != id {
        id = regions[id].parent;
    }
    let mut at = first;
    while regions[at].parent != id {
        let next = regions[at].parent;
        regions[at].parent = id;
        at = next;
    }
    id
}
fn join(regions: &mut [Region], a: usize, b: usize) -> usize {
    let (mut a, mut b) = (root(regions, a), root(regions, b));
    if a == b {
        return a;
    }
    if regions[a].size < regions[b].size {
        std::mem::swap(&mut a, &mut b);
    }
    regions[b].parent = a;
    regions[a].size += regions[b].size;
    a
}
fn rgb(color: u32) -> [f64; 3] {
    [
        (color & 255) as f64,
        ((color >> 8) & 255) as f64,
        ((color >> 16) & 255) as f64,
    ]
}
fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}



fn distribute_inland_ink(
    spans: &mut [Vec<RegionSpan>], regions: &[Region], fills: &[[f64; 3]], sea: &[bool],
) -> bool {
    const REACH: usize = 24;
    let ink: Vec<_> = fills.iter().enumerate().map(|(i, c)| {
        let high = c[0].max(c[1]).max(c[2]);
        let low = c[0].min(c[1]).min(c[2]);
        sea[i] && high <= 105.0 && high - low <= 30.0
    }).collect();
    
    
    if !ink.contains(&true) || !fills.iter().enumerate().any(|(i,c)| sea[i] && c[2] > c[0] + 16.0) {
        return false;
    }
    let is_ink = |id: usize| id != NONE && ink[regions[id].fill];
    let is_land = |id: usize| id != NONE && !sea[regions[id].fill];
    let mut edits = Vec::new();
    for (y,row) in spans.iter().enumerate() {
        if !row.iter().any(|s| is_ink(s.region)) { continue; }
        let mut output = Vec::<RegionSpan>::new();
        let mut changed = false;
        let mut append = |end, region| {
            if let Some(last) = output.last_mut().filter(|s| s.region == region) { last.end = end; }
            else { output.push(RegionSpan { end, region }); }
        };
        let mut start = 0;
        for (i, s) in row.iter().enumerate() {
            let end = s.end as usize;
            if !is_ink(s.region) { append(s.end,s.region); start=end; continue; }
            let horizontal = i.checked_sub(1).zip(row.get(i+1)).and_then(|(j,right)| {
                let left=row[j].region;
                (end-start <= REACH && is_land(left) && is_land(right.region) && left != right.region)
                    .then_some((left,right.region))
            });
            for x in start..end {
                let mut best = horizontal.map(|(a,b)| (end-start, if x-start < end-x {a} else {b}));
                let shore = |up: bool| -> Option<(usize,usize)> {
                    for d in 1..=REACH {
                        let yy=if up {y.checked_sub(d)?} else {y+d};
                        let r=spans.get(yy)?;
                        let id=r[r.partition_point(|p| p.end as usize <= x)].region;
                        if !is_ink(id) {return is_land(id).then_some((d,id));}
                    }
                    None
                };
                if let Some((a,b))=shore(true).and_then(|a| shore(false).map(|b|(a,b))) {
                    let width=a.0+b.0-1;
                    if a.1!=b.1 && width<=REACH && best.map_or(true, |v| width<v.0) {
                        best=Some((width, if a.0<=b.0 {a.1} else {b.1}));
                    }
                }
                changed |= best.is_some();
                append((x+1) as u32,best.map_or(s.region, |v|v.1));
            }
            start=end;
        }
        if changed { edits.push((y,output)); }
    }
    if edits.is_empty() { return false; }
    for (y,row) in edits { spans[y]=row; }
    true
}



fn drawing_classes(colors: &HashMap<u32,usize>, fills: &[[f64;3]], sea: &[bool])
    -> Option<(usize,usize,usize)> {
    let nearest = |target| fills.iter().enumerate().min_by(|a,b|
        distance(*a.1,target).total_cmp(&distance(*b.1,target))).map(|(i,_)|i);
    let paper = nearest([255.;3])?;
    let water = nearest([0.,126.,255.])?;
    let ink = nearest([0.;3])?;
    if sea[paper] || !sea[water] || ink == paper || ink == water { return None; }
    let mut counts = [0usize;4];
    for (&color,&n) in colors {
        if color >> 24 <= 24 {continue;}
        let [r,g,b]=rgb(color);
        let kind=if r.min(g).min(b)>220. {0}
            else if b-r>60. && b>g && g>r {1}
            else if r.max(g).max(b)<110. && r.max(g).max(b)-r.min(g).min(b)<32. {2}
            else {3};
        counts[kind]+=n;
    }
    let total=counts.iter().sum::<usize>();
    (counts[0]>total/20 && counts[1]>total/20 && counts[2]>0
        && counts[2]<total/12 && counts[3]<total/20).then_some((paper,water,ink))
}



fn absorb_drawing_lines(spans: &mut [Vec<RegionSpan>], regions: &[Region], ink: usize, w:usize) {
    use std::collections::VecDeque;
    let h=spans.len();
    let owner_at=|x:usize,y:usize| {
        let row=&spans[y];
        row[row.partition_point(|s| s.end as usize<=x)].region
    };
    let neighbours=|x:usize,y:usize| [
        (x.saturating_sub(1),y), ((x+1).min(w-1),y),
        (x,y.saturating_sub(1)), (x,(y+1).min(h-1))
    ];
    let mut owners=HashMap::new();
    let mut queue=VecDeque::new();
    for (y,row) in spans.iter().enumerate() {
        let mut start=0;
        for span in row {
            if span.region!=NONE && regions[span.region].fill==ink {
                for x in start..span.end as usize {
                    if let Some(id)=neighbours(x,y).into_iter().map(|(x,y)|owner_at(x,y))
                        .find(|&id|id!=NONE && regions[id].fill!=ink) {
                        let key=y*w+x;
                        owners.insert(key,id);
                        queue.push_back(key);
                    }
                }
            }
            start=span.end as usize;
        }
    }
    while let Some(key)=queue.pop_front() {
        let id=owners[&key];
        for (x,y) in neighbours(key%w,key/w) {
            let other=owner_at(x,y);
            if other==NONE || regions[other].fill!=ink {continue;}
            let next=y*w+x;
            if let std::collections::hash_map::Entry::Vacant(slot)=owners.entry(next) {
                slot.insert(id);
                queue.push_back(next);
            }
        }
    }
    for (y,row) in spans.iter_mut().enumerate() {
        if !row.iter().any(|s|s.region!=NONE && regions[s.region].fill==ink) {continue;}
        let mut result=Vec::<RegionSpan>::new();
        let mut append=|region,end| {
            if let Some(last)=result.last_mut().filter(|s|s.region==region) {last.end=end;}
            else {result.push(RegionSpan{region,end});}
        };
        let mut start=0;
        for s in row.iter() {
            if s.region!=NONE && regions[s.region].fill==ink {
                for x in start..s.end as usize {append(*owners.get(&(y*w+x)).unwrap_or(&s.region),(x+1) as u32);}
            } else {append(s.region,s.end);}
            start=s.end as usize;
        }
        *row=result;
    }
}

pub fn run(input: &mut impl Read, raster_preview: bool) -> Result<(), String> {
    let started = std::time::Instant::now();
    let out_w = super::read_u32(input)? as usize;
    let out_h = super::read_u32(input)? as usize;
    let mode = super::read_u32(input)?;
    let target = super::read_u32(input)? as usize;
    let ratio = super::read_f64(input)?;
    let minimum = super::read_u32(input)? as usize;
    let tolerance = super::read_f64(input)?;
    let terrain_mode = super::read_u32(input)?;
    let wrap = super::read_u32(input)?;
    let size = super::read_u32(input)? as usize;
    if out_w == 0
        || out_h == 0
        || out_w % 8 != 0
        || out_h % 8 != 0
        || out_w / 8 * out_h / 8 > 1_073_741_819
        || mode > 4
        || target == 0
        || target > 32768
        || !(1.0..=99.0).contains(&ratio)
        || minimum > 1_000_000_000
        || !(0.0..=255.0).contains(&tolerance)
        || terrain_mode > 2
        || wrap > 1
        || size > 64 * 1024 * 1024
    {
        return Err("Invalid large image generation request".into());
    }
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    let mut extra = [0];
    if input.read(&mut extra).map_err(|e| e.to_string())? != 0 {
        return Err("Unexpected image data".into());
    }
    let mut rows: Vec<Vec<ColorSpan>> = Vec::new();
    let mut colors = HashMap::<u32, usize>::new();
    let mut collect_row = |w: usize, _h: usize, _y: usize, rgba: &[u8]| {
        let mut row = Vec::new();
        let mut x = 0;
        while x < w {
            let color = u32::from_le_bytes(rgba[x * 4..x * 4 + 4].try_into().unwrap());
            let start = x;
            x += 1;
            while x < w && rgba[x * 4..x * 4 + 4] == rgba[start * 4..start * 4 + 4] {
                x += 1;
            }
            *colors.entry(color).or_default() += x - start;
            row.push(ColorSpan {
                end: x as u32,
                color,
            });
        }
        rows.push(row);
        Ok(())
    };
    let (w,h) = if raster_preview {
        let (w,h)=(out_w/8,out_h/8);
        if w*h>1_500_000 || size!=w*h*4 {return Err("Invalid preview raster".into());}
        for (y,rgba) in bytes.chunks_exact(w*4).enumerate() {collect_row(w,h,y,rgba)?;}
        (w,h)
    } else {png_decode::rows(&bytes,collect_row)?};
    drop(bytes);
    let mut order: Vec<_> = colors
        .iter()
        .filter(|(c, _)| **c >> 24 > 24)
        .map(|(&c, &n)| (c, n))
        .collect();
    order.sort_unstable_by_key(|&(c, n)| (std::cmp::Reverse(n), c));
    let mut fills = Vec::new();
    for &(color, count) in &order {
        if count < (w * h / 10000).max(16) && !fills.is_empty() {
            break;
        }
        let c = rgb(color);
        if fills.iter().all(|&f| distance(c, f) >= tolerance * tolerance) {
            fills.push(c);
        }
        if fills.len() == 64 {
            break;
        }
    }
    if fills.is_empty() {
        return Err("imageStrictRegions".into());
    }
    
    
    if fills.len() == 1 {
        if let Some(&(color, _)) = order.iter()
            .filter(|&&(_, count)| count >= (w * h / 10000).max(16))
            .max_by(|&&(a, ac), &&(b, bc)| {
                (distance(rgb(a), fills[0]) * (ac as f64).sqrt())
                    .total_cmp(&(distance(rgb(b), fills[0]) * (bc as f64).sqrt()))
            })
        {
            if distance(rgb(color), fills[0]) >= 24.0 * 24.0 {
                fills.push(rgb(color));
            }
        }
    }
    eprintln!("PNG palette: {} source colors; {} fills; tolerance {}", colors.len(), fills.len(), tolerance);
    let mut mapping = HashMap::new();
    let mut weights = vec![0usize; fills.len()];
    for (&color, &count) in &colors {
        let classified = if color >> 24 <= 24 {
            NONE
        } else {
            let c = rgb(color);
            (0..fills.len())
                .min_by(|&a, &b| distance(c, fills[a]).total_cmp(&distance(c, fills[b])))
                .unwrap()
        };
        mapping.insert(color, classified);
        if classified != NONE {
            weights[classified] += count;
        }
    }
    
    let brightness = |c: [f64; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    let mut centers = [
        fills[0],
        *fills
            .iter()
            .max_by(|&&a, &&b| distance(a, fills[0]).total_cmp(&distance(b, fills[0])))
            .unwrap(),
    ];
    let mut group = vec![0; fills.len()];
    for _ in 0..16 {
        let mut sums = [[0.0; 4]; 2];
        for (i, &f) in fills.iter().enumerate() {
            group[i] = usize::from(distance(f, centers[0]) > distance(f, centers[1]));
            let s = &mut sums[group[i]];
            for c in 0..3 {
                s[c] += f[c] * weights[i] as f64;
            }
            s[3] += weights[i] as f64;
        }
        for g in 0..2 {
            if sums[g][3] > 0.0 {
                for c in 0..3 {
                    centers[g][c] = sums[g][c] / sums[g][3];
                }
            }
        }
    }
    let light = usize::from(brightness(centers[0]) < brightness(centers[1]));
    let sea_group = if terrain_mode == 2 { light } else { 1 - light };
    let sea: Vec<_> = group
        .iter()
        .map(|&g| g == sea_group && fills.len() > 1)
        .collect();
    let drawing=drawing_classes(&colors,&fills,&sea);
    if let Some((paper,water,ink))=drawing {
        for (&color,id) in &mut mapping {
            if *id==NONE {continue;}
            let [r,g,b]=rgb(color);
            *id=if b-r>28. && b>g && g>=r {water}
                else if (r+g+b)/3.0<170. {ink} else {paper};
        }
    }
    let mut regions: Vec<Region> = Vec::new();
    let mut spans: Vec<Vec<RegionSpan>> = Vec::with_capacity(h);
    for (y, row) in rows.iter().enumerate() {
        let mut current = Vec::<RegionSpan>::new();
        let mut x = 0usize;
        let mut above = 0;
        for run in row {
            let end = run.end as usize;
            let fill = mapping[&run.color];
            if let Some(last) = current.last_mut() {
                if last.region != NONE
                    && fill != NONE
                    && regions[root_index(&regions, last.region)].fill == fill
                {
                    regions[last.region].size += end - x;
                    last.end = run.end;
                    x = end;
                    continue;
                }
            }
            let region = if fill == NONE {
                NONE
            } else {
                let id = regions.len();
                regions.push(Region {
                    parent: id,
                    size: end - x,
                    fill,
                    x,
                    y,
                });
                id
            };
            current.push(RegionSpan {
                end: run.end,
                region,
            });
            x = end;
        }
        let mut x = 0;
        if y > 0 {
            let previous = &spans[y - 1];
            for run in &mut current {
                while above < previous.len() && previous[above].end as usize <= x {
                    above += 1;
                }
                let mut n = above;
                while n < previous.len() && (if n == 0 { 0 } else { previous[n - 1].end }) < run.end
                {
                    let other = previous[n].region;
                    if run.region != NONE
                        && other != NONE
                        && regions[run.region].fill == regions[other].fill
                    {
                        run.region = join(&mut regions, run.region, other);
                    }
                    n += 1;
                }
                x = run.end as usize;
            }
        }
        spans.push(current);
    }
    drop(rows);
    drop(mapping);
    drop(colors);
    let roots: Vec<_> = (0..regions.len()).map(|i| root(&mut regions, i)).collect();
    for row in &mut spans {
        for s in row {
            if s.region != NONE {
                s.region = roots[s.region];
            }
        }
    }
    let changed_ink=if let Some((_,_,ink))=drawing {
        absorb_drawing_lines(&mut spans,&regions,ink,w);
        true
    } else { distribute_inland_ink(&mut spans, &regions, &fills, &sea) };
    if changed_ink {
      for r in &mut regions { r.size=0; }
      for (y,row) in spans.iter().enumerate() {
        let mut start=0;
        for span in row {
            if span.region!=NONE {
                let r=&mut regions[span.region];
                if r.size==0 { r.x=start; r.y=y; }
                r.size+=span.end as usize-start;
            }
            start=span.end as usize;
        }
      }
    }
    let mut source_roots: Vec<_> = (0..regions.len())
        .filter(|&i| regions[i].parent == i && regions[i].size > 0)
        .collect();
    source_roots.sort_unstable_by_key(|&i| (regions[i].y, regions[i].x));
    let source_count = source_roots.len();
    let mut tiny_owner = HashMap::new();
    let mut changed = 0usize;
    for kind in [false, true] {
        let mut candidates: Vec<_> = source_roots
            .iter()
            .copied()
            .filter(|&r| sea[regions[r].fill] == kind && regions[r].size >= minimum)
            .collect();
        
        
        if candidates.is_empty() {
            if let Some(&largest) = source_roots.iter().filter(|&&r| sea[regions[r].fill] == kind)
                .max_by_key(|&&r| (regions[r].size, std::cmp::Reverse((regions[r].y, regions[r].x))))
            {
                candidates.push(largest);
            }
        }
        for &r in &source_roots {
            if sea[regions[r].fill] != kind || regions[r].size >= minimum || candidates.contains(&r) {
                continue;
            }
            if let Some(&owner) = candidates.iter().min_by_key(|&&n| {
                regions[n].x.abs_diff(regions[r].x).pow(2)
                    + regions[n].y.abs_diff(regions[r].y).pow(2)
            }) {
                tiny_owner.insert(r, owner);
                changed += regions[r].size;
            }
        }
    }
    for row in &mut spans {
        for s in row {
            if let Some(&id) = tiny_owner.get(&s.region) {
                s.region = id;
            }
        }
    }
    source_roots.retain(|r| !tiny_owner.contains_key(r));
    let follows_source = drawing.is_some() || (mode != 0 && mode != 3);
    if follows_source && source_roots.len() > 32768 {
        return Err("imageShapeCapacity".into());
    }
    
    
    let mut ids = HashMap::new();
    let mut representatives = Vec::new();
    let mut by_fill = HashMap::new();
    for &r in &source_roots {
        let id = if follows_source { representatives.len() }
            else { *by_fill.entry(regions[r].fill).or_insert(representatives.len()) };
        if id == representatives.len() { representatives.push(r); }
        ids.insert(r, id);
    }
    source_roots = representatives;
    for row in &mut spans {
        for s in row {
            if s.region != NONE {
                s.region = ids[&s.region];
            }
        }
    }
    let mut count = source_roots.len();
    let (columns, lines) = (out_w / 8, out_h / 8);
    let mut divisor = columns;
    let mut remainder = lines;
    while remainder != 0 {
        (divisor, remainder) = (remainder, divisor % remainder);
    }
    let required = ((columns * lines) as f64 / 16_777_216.0)
        .sqrt()
        .ceil()
        .max(1.0) as usize;
    let factor = (required..=divisor)
        .find(|&n| divisor % n == 0)
        .unwrap_or(1);
    let (gw, gh) = (columns / factor, lines / factor);
    if gw == 0 || gh == 0 {
        return Err("Invalid compact image grid".into());
    }
    let mut sampled = vec![-1i16; gw * gh];
    let mut seen = vec![0usize; count];
    for y in 0..gh {
        let sy = ((y * 2 + 1) * h / (gh * 2)).min(h - 1);
        let row = &spans[sy];
        let mut at = 0;
        for x in 0..gw {
            let sx = ((x * 2 + 1) * w / (gw * 2)).min(w - 1);
            while row[at].end as usize <= sx {
                at += 1;
            }
            let id = row[at].region;
            if id != NONE {
                sampled[y * gw + x] = id as i16;
                seen[id] += 1;
            }
        }
    }
    
    
    for (y, row) in spans.iter().enumerate() {
        let gy = (y * gh / h).min(gh - 1);
        let mut x = 0;
        for s in row {
            let id = s.region;
            if id != NONE && seen[id] == 0 {
                let left = x * gw / w;
                let right = ((s.end as usize * gw).div_ceil(w)).min(gw);
                for gx in left..right {
                    let c = gy * gw + gx;
                    let old = sampled[c];
                    if old < 0 || seen[old as usize] > 1 {
                        if old >= 0 {
                            seen[old as usize] -= 1;
                        }
                        sampled[c] = id as i16;
                        seen[id] = 1;
                        break;
                    }
                }
            }
            x = s.end as usize;
        }
    }
    if seen.contains(&0) {
        let mut owners: Vec<_> = (0..count).collect();
        for id in 0..count {
            if seen[id] != 0 {
                continue;
            }
            let source = &regions[source_roots[id]];
            owners[id] = (0..count)
                .filter(|&n| seen[n] > 0 && sea[regions[source_roots[n]].fill] == sea[source.fill])
                .min_by_key(|&n| {
                    let other = &regions[source_roots[n]];
                    other.x.abs_diff(source.x).pow(2) + other.y.abs_diff(source.y).pow(2)
                })
                .ok_or("Output grid cannot represent both terrain types")?;
        }
        let mut compact = vec![0; count];
        let mut next = 0;
        for id in 0..count {
            if seen[id] > 0 {
                compact[id] = next;
                next += 1;
            }
        }
        for id in 0..count {
            compact[id] = compact[owners[id]];
        }
        for id in &mut sampled {
            if *id >= 0 {
                *id = compact[*id as usize] as i16;
            }
        }
        for row in &mut spans {
            for s in row {
                if s.region != NONE {
                    s.region = compact[s.region];
                }
            }
        }
        source_roots = source_roots
            .into_iter()
            .enumerate()
            .filter_map(|(id, r)| (seen[id] > 0).then_some(r))
            .collect();
        eprintln!("PNG grid fitting: {} source regions share same-terrain hit cells; all source contour pixels retained",count-next);
        count = next;
    }
    let terrain: Vec<_> = source_roots
        .iter()
        .map(|&r| u8::from(!sea[regions[r].fill]))
        .collect();
    let area_fills: Vec<_> = source_roots.iter().map(|&r| regions[r].fill).collect();
    drop(regions);
    let rgba: Vec<_> = sampled
        .iter()
        .flat_map(|&id| {
            if id < 0 {
                [0, 0, 0, 0]
            } else {
                let c = fills[area_fills[id as usize]];
                [c[0] as u8, c[1] as u8, c[2] as u8, 255]
            }
        })
        .collect();
    let source_terrain = terrain.clone();
    let mut image = Input {
        width: gw,
        height: gh,
        scale: out_w as f64 / gw as f64,
        scale_y: out_h as f64 / gh as f64,
        rgba,
        ids: sampled,
        pixel_fills: Vec::new(),
        fills,
        area_fills,
        terrain,
        region_by_area: (0..count).collect(),
    };
    if !follows_source {
        super::partition::terrain_regions(&mut image, wrap == 1)?;
    }
    let sources = if mode == 0 || mode == 1 || mode == 4 {
        super::partition::subdivide(&mut image, target, ratio, wrap == 1)?
    } else {
        (0..image.area_fills.len()).collect()
    };
    if raster_preview {
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        let write_error = |e: std::io::Error| e.to_string();
        for n in [gw, gh, sources.len()] {
            out.write_all(&(n as u32).to_le_bytes()).map_err(write_error)?;
        }
        for id in &image.ids {
            out.write_all(&id.to_le_bytes()).map_err(write_error)?;
        }
        out.write_all(&image.terrain).map_err(write_error)?;
        return out.flush().map_err(write_error);
    }
    let owner_groups: Vec<_> = if follows_source { sources.clone() }
        else { image.terrain.iter().map(|&terrain| terrain as usize).collect() };
    let mut coastal_ownership = super::coastal_ownership::CoastalOwnership::default();
    let mut expanded: Vec<Vec<Span>> = Vec::with_capacity(h);
    for (y, row) in spans.iter().enumerate() {
        let gy = (y * gh / h).min(gh - 1);
        let mut result = Vec::<Span>::new();
        let mut x = 0;
        for run in row {
            while x < (run.end as usize) {
                let gx = (x * gw / w).min(gw - 1);
                let end = (run.end as usize).min(((gx + 1) * w).div_ceil(gw));
                let mut id = image.ids[gy * gw + gx] as i32;
                if run.region == NONE {
                    id = -1;
                } else {
                    let group = if follows_source { run.region } else { source_terrain[run.region] as usize };
                    if id < 0 || owner_groups[id as usize] != group {
                        id = coastal_ownership.reserve(y, result.len(), x, end, group)?;
                    }
                }
                if let Some(last) = result.last_mut().filter(|last| last.id == id) {
                    last.end = end as u32;
                } else {
                    result.push(Span {
                        end: end as u32,
                        id,
                    });
                }
                x = end;
            }
        }
        expanded.push(result);
    }
    coastal_ownership.complete(&mut expanded, &image, &owner_groups, w, wrap == 1)?;
    let recognition = super::source::Recognition {
        source_count,
        changed,
        exterior: false,
    };
    image.scale = 8.0;
    image.scale_y = 8.0;
    let mut output = super::metadata::encode(
        &image,
        &sources,
        wrap == 1,
        Some((&recognition, minimum)),
        None,
    )?;
    if factor > 1 {
        output[0..4].copy_from_slice(&0x334e4757u32.to_le_bytes());
        let extension: [u32; 3] = [out_w as u32, out_h as u32, factor as u32];
        output.splice(32..32, extension.into_iter().flat_map(u32::to_le_bytes));
    }
    eprintln!(
        "PNG recognition {} ms; {} source regions; {} generated areas; full source {}x{}",
        started.elapsed().as_millis(),
        source_count,
        sources.len(),
        w,
        h
    );
    let mut mesh = span_mesh::build(&expanded, w, sources.len())?;
    super::generated_boundaries::smooth(&mut mesh, &image, w as f64 / gw as f64, h as f64 / gh as f64)?;
    image.width = w;
    image.height = h;
    image.scale = out_w as f64 / w as f64;
    image.scale_y = out_h as f64 / h as f64;
    let geometry = mesh.encode_sampled(&image, |x, y| {
        let row = &expanded[y];
        let i = row.partition_point(|s| s.end as usize <= x);
        let id = row[i].id;
        (id >= 0).then(|| image.terrain[id as usize] == 1)
    });
    output.extend_from_slice(&geometry);
    eprintln!(
        "PNG complete {} ms; {} bytes",
        started.elapsed().as_millis(),
        output.len()
    );
    std::io::stdout()
        .lock()
        .write_all(&output)
        .map_err(|e| e.to_string())
}

fn root_index(regions: &[Region], mut id: usize) -> usize {
    while regions[id].parent != id {
        id = regions[id].parent;
    }
    id
}
